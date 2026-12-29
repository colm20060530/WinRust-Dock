use super::*;
use windows::{
    Data::Pdf::*,
    Graphics::Imaging::*,
    Storage::{StorageFile, Streams::InMemoryRandomAccessStream},
    core::{HSTRING, Result},
};

#[derive(Clone)]
pub struct Page {
    pub pixels: std::sync::Arc<Vec<u8>>,
    pub width: i32,
    pub height: i32,
    pub number: u32,
    pub count: u32,
}

fn render(doc: &PdfDocument, n: u32, count: u32) -> Result<Page> {
    let page = doc.GetPage(n)?;
    let size = page.Size()?;
    let scale = 2048.0 / size.Width.max(size.Height).max(1.0);
    let opts = PdfPageRenderOptions::new()?;
    opts.SetDestinationWidth((size.Width * scale).clamp(1.0, 2048.0) as u32)?;
    opts.SetDestinationHeight((size.Height * scale).clamp(1.0, 2048.0) as u32)?;
    let buf = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&buf, &opts)?.join()?;
    page.Close()?;
    buf.Seek(0)?;
    let decoder = BitmapDecoder::CreateAsync(&buf)?.join()?;
    bitmap(decoder, n, count)
}
pub fn image(path: &Path) -> Result<Page> {
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let buf = file.OpenReadAsync()?.join()?;
    bitmap(BitmapDecoder::CreateAsync(&buf)?.join()?, 0, 1)
}
fn bitmap(decoder: BitmapDecoder, n: u32, count: u32) -> Result<Page> {
    let mut width = decoder.PixelWidth()? as i32;
    let mut height = decoder.PixelHeight()? as i32;
    let transform = BitmapTransform::new()?;
    if width.max(height) > 4096 {
        let scale = 4096.0 / width.max(height) as f64;
        width = ((width as f64 * scale) as i32).max(1);
        height = ((height as f64 * scale) as i32).max(1);
        transform.SetScaledWidth(width as u32)?;
        transform.SetScaledHeight(height as u32)?;
    }
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80070057u32 as i32,
        )));
    }
    let pixels = decoder
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
            &transform,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?
        .DetachPixelData()?
        .to_vec();
    if pixels.len() != width as usize * height as usize * 4 {
        return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
            0x80070057u32 as i32,
        )));
    }
    Ok(Page {
        width,
        height,
        pixels: std::sync::Arc::new(pixels),
        number: n,
        count,
    })
}

pub fn read(path: &Path, requests: std::sync::mpsc::Receiver<u32>, publish: impl Fn(Page)) -> Result<()> {
    use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let doc = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let count = doc.PageCount()?;
    // Two pages, shared with the UI. No extra thread or idle polling.
    let mut current = render(&doc, 0, count)?;
    publish(current.clone());
    let mut spare = None;
    let mut forward = true;
    loop {
        let adjacent = if forward {
            current.number.checked_add(1)
        } else {
            current.number.checked_sub(1)
        };
        let request = match requests.recv_timeout(std::time::Duration::from_millis(65)) {
            Ok(n) => n,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if let Some(n) = adjacent.filter(|n| *n < count) {
                    if spare.as_ref().is_none_or(|p: &Page| p.number != n) {
                        spare = None;
                        if let Ok(pg) = render(&doc, n, count) {
                            spare = Some(pg);
                        }
                    }
                }
                let Ok(n) = requests.recv() else { break };
                n
            }
        };
        let n = requests.try_iter().last().unwrap_or(request).min(count.saturating_sub(1));
        if n != current.number {
            forward = n > current.number;
            let next = match spare.take() {
                Some(p) if p.number == n => p,
                _ => render(&doc, n, count)?,
            };
            spare = Some(std::mem::replace(&mut current, next));
        }
        publish(current.clone());
    }
    Ok(())
}

#[derive(Default)]
pub struct Canvas {
    pub page: Option<Page>,
    pub zoom: f32,
    pub offset: (i32, i32),
    pub drag: Option<(i32, i32)>,
}
thread_local! {pub static VIEW:std::cell::RefCell<Canvas>=Default::default();}
pub unsafe fn draw(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let target = BeginPaint(hwnd, &mut ps);
        let mut r = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        // Compose the whole client offscreen before touching the visible surface.
        let dc = CreateCompatibleDC(target);
        let surface = CreateCompatibleBitmap(target, r.right, r.bottom);
        if dc.is_null() || surface.is_null() {
            if !surface.is_null() {
                DeleteObject(surface);
            }
            if !dc.is_null() {
                DeleteDC(dc);
            }
            EndPaint(hwnd, &ps);
            return;
        }
        let previous = SelectObject(dc, surface);
        FillRect(dc, &r, GetStockObject(DKGRAY_BRUSH) as _);
        VIEW.with_borrow(|v| {
            if let Some(p) = &v.page {
                let scale = ((r.right - 16) as f32 / p.width as f32).min((r.bottom - 16) as f32 / p.height as f32) * v.zoom;
                let w = (scale * p.width as f32) as i32;
                let h = (scale * p.height as f32) as i32;
                if w < 1 || h < 1 {
                    return;
                }
                let mut info: BITMAPINFO = std::mem::zeroed();
                info.bmiHeader = BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as _,
                    biWidth: p.width,
                    biHeight: -p.height,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                };
                SetStretchBltMode(dc, HALFTONE);
                SetBrushOrgEx(dc, 0, 0, null_mut());
                StretchDIBits(
                    dc,
                    (r.right - w) / 2 + v.offset.0,
                    (r.bottom - h) / 2 + v.offset.1,
                    w,
                    h,
                    0,
                    0,
                    p.width,
                    p.height,
                    p.pixels.as_ptr() as _,
                    &info,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
            }
        });
        BitBlt(target, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
        SelectObject(dc, previous);
        DeleteObject(surface);
        DeleteDC(dc);
        EndPaint(hwnd, &ps);
    }
}
