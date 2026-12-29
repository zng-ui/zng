#![doc(html_favicon_url = "https://zng-ui.github.io/res/zng-logo-icon.png")]
#![doc(html_logo_url = "https://zng-ui.github.io/res/zng-logo.png")]
//!
//! Windows native [stock icons].
//!
//! An image source with multiple size entries is provided for each icon. The extension
//! also registers [`ICONS`] handlers that provide the icons, see [`name_to_id`] for
//! a list of icon names.
//!
//! The icons are dynamically loaded from the system on demand, only available on Windows.
//!
//! [stock icons]: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-shstockiconid
//! [`ICONS`]: struct@zng_wgt::ICONS
//!
//! # Crate
//!
#![doc = include_str!(concat!("../", std::env!("CARGO_PKG_README")))]
#![warn(unused_extern_crates)]
#![warn(missing_docs)]

zng_wgt::enable_widget_macros!();

#[cfg(windows)]
zng_env::on_process_start!(|_| {
    zng_app::APP.on_init(zng_app::hn!(|args| {
        if args.is_minimal {
            return;
        }

        use zng_wgt::{ICONS, IconRequestArgs, prelude::UiNode, wgt_fn};

        // register icons
        ICONS.register(wgt_fn!(|args: IconRequestArgs| {
            if let Some(strong_key) = args.name().strip_prefix("windows/stock/")
                && let Some(id) = name_to_id(strong_key)
            {
                return image(id);
            }

            UiNode::nil()
        }));

        ICONS.register_fallback(wgt_fn!(|args: IconRequestArgs| {
            if let Some(id) = name_to_id(args.name()) {
                return image(id);
            }
            UiNode::nil()
        }));
    }));
});
#[cfg(windows)]
fn image(id: i32) -> UiNode {
    Image! {
        source = IMAGES.image_task(
            async move {
                match read(id).await {
                    Ok(s) => s,
                    Err(e) => ImageSource::new_error(e.to_txt()),
                }
            },
            ImageOptions::none(),
            None,
        );
    }
}

use std::io;

#[cfg(windows)]
use zng_app::widget::node::UiNode;
use zng_ext_image::ImageSource;
#[cfg(windows)]
use zng_ext_image::{ColorType, IMAGES, ImageDataFormat, ImageEntryKind, ImageOptions};
#[cfg(windows)]
use zng_task::parking_lot::Mutex;
#[cfg(windows)]
use zng_wgt::prelude::{
    Px, PxSize, ToTxt as _,
    task::channel::{IpcBytes, IpcBytesMut},
};
#[cfg(windows)]
use zng_wgt_image::Image;

/// Read the icon identified by the [stock icon id] value.
///
/// The image source will be [`ImageSource::Entries`] with BGRA8 data, or [`ImageSource::Data`] if
/// the icon has only one size.
///
/// Only works on Windows, other systems always returns `NotFound`.
///
/// On [`ICONS`] the image is presented using the [`Image!`] widget.
///
/// [stock icon id]: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-shstockiconid
/// [`Image!`]: struct@zng_wgt_image::Image
/// [`ICONS`]: struct@zng_wgt::ICONS
pub async fn read(stock_icon_id: i32) -> io::Result<ImageSource> {
    zng_task::wait(move || read_impl(stock_icon_id)).await
}

/// Read the icon identified by the [stock icon id] value.
///
/// The returned value is the same as [`read`]. Windows can take up to 100ms to read the icon.
///
/// [stock icon id]: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-shstockiconid
pub fn read_blocking(stock_icon_id: i32) -> io::Result<ImageSource> {
    read_impl(stock_icon_id)
}

#[cfg(not(windows))]
fn read_impl(_: i32) -> io::Result<ImageSource> {
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        "Windows stock icons are only available on Windows",
    ))
}
#[cfg(windows)]
fn read_impl(id: i32) -> io::Result<ImageSource> {
    use std::ffi::c_void;
    use std::mem::size_of;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    };
    use windows::Win32::UI::Controls::{IImageList2, ILD_PRESERVEALPHA, ILD_TRANSPARENT};
    use windows::Win32::UI::Shell::{
        SHGSI_SYSICONINDEX, SHGetImageList, SHGetStockIconInfo, SHIL_EXTRALARGE, SHIL_JUMBO, SHIL_LARGE, SHIL_SMALL, SHSTOCKICONID,
        SHSTOCKICONINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
    use windows::core::Result;

    struct IconPixels {
        pub size: PxSize,
        pub bgra: IpcBytes,
    }
    fn has_content_outside_top_left_corner(bgra: &[u8], width: u32, height: u32, corner_px: u32) -> bool {
        const ALPHA_THRESHOLD: u8 = 8;

        let width = width as usize;
        let height = height as usize;
        let corner_px = corner_px as usize;

        debug_assert!(corner_px < width && corner_px < height);

        let stride = width * 4;
        let corner_x = corner_px.min(width);
        let corner_y = corner_px.min(height);
        let top_skip = corner_x * 4;

        let mut offset = 0;

        for _ in 0..corner_y {
            let row = &bgra[offset..offset + stride];
            offset += stride;
            if row[top_skip..].as_chunks::<4>().0.iter().any(|px| px[3] > ALPHA_THRESHOLD) {
                return true;
            }
        }

        for _ in corner_y..height {
            let row = &bgra[offset..offset + stride];
            offset += stride;
            if row.as_chunks::<4>().0.iter().any(|px| px[3] > ALPHA_THRESHOLD) {
                return true;
            }
        }

        false
    }
    fn get_stock_icon_buffers(siid: SHSTOCKICONID) -> Result<Vec<IconPixels>> {
        let mut info = SHSTOCKICONINFO {
            cbSize: size_of::<SHSTOCKICONINFO>() as u32,
            ..Default::default()
        };

        static SHELL_ICON_LOCK: Mutex<()> = Mutex::new(());
        let _serial = SHELL_ICON_LOCK.lock();

        // SAFETY: strongly typed, query only the image list index, no icon allocs yet
        unsafe {
            SHGetStockIconInfo(siid, SHGSI_SYSICONINDEX, &mut info)?;
        }

        let list_sizes = [SHIL_JUMBO, SHIL_EXTRALARGE, SHIL_LARGE, SHIL_SMALL];
        let mut buffers = Vec::with_capacity(list_sizes.len());

        for size in list_sizes {
            // SAFETY: valid size from the list
            let list: IImageList2 = unsafe { SHGetImageList(size as i32)? };

            // SAFETY: valid call
            let hicon = unsafe { list.GetIcon(info.iSysImageIndex, ILD_TRANSPARENT.0 | ILD_PRESERVEALPHA.0)? };
            if hicon.is_invalid() {
                continue;
            }

            let pixels_res = extract_hicon_bgra(hicon);
            // SAFETY: strongly typed, hicon is valid allocation
            unsafe {
                let _ = DestroyIcon(hicon);
            }
            let pixels = pixels_res?;

            let w = pixels.size.width.0 as u32;
            let h = pixels.size.height.0 as u32;

            if size == SHIL_JUMBO && w >= 256 && h >= 256 && !has_content_outside_top_left_corner(&pixels.bgra, w, h, 48) {
                continue;
            }

            if buffers.iter().any(|b: &IconPixels| b.size == pixels.size) {
                continue;
            }

            buffers.push(pixels);
        }

        Ok(buffers)
    }
    fn extract_hicon_bgra(hicon: HICON) -> Result<IconPixels> {
        let mut icon_info = ICONINFO::default();
        // SAFETY: strongly typed, icon is cleanup later with a drop guard
        unsafe { GetIconInfo(hicon, &mut icon_info) }?;

        struct BitmapGuard(ICONINFO);
        impl Drop for BitmapGuard {
            fn drop(&mut self) {
                // SAFETY: strongly typed, allocation is validated before delete
                unsafe {
                    if !self.0.hbmColor.is_invalid() {
                        let _ = DeleteObject(self.0.hbmColor.into());
                    }
                    if !self.0.hbmMask.is_invalid() {
                        let _ = DeleteObject(self.0.hbmMask.into());
                    }
                }
            }
        }
        let _guard = BitmapGuard(icon_info);

        if icon_info.hbmColor.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }

        let mut bmp = BITMAP::default();
        // SAFETY: valid read, correct size
        if unsafe {
            GetObjectW(
                icon_info.hbmColor.into(),
                size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut c_void),
            )
        } == 0
        {
            return Err(windows::core::Error::from_win32());
        }

        let width = bmp.bmWidth as u32;
        let height = bmp.bmHeight as u32;
        let mut bgra = IpcBytesMut::new_blocking((width * height * 4) as usize)?;

        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32), // Negative height = top-down row order
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // SAFETY: valid call, device context is cleanup before any return
        let hdc = unsafe { CreateCompatibleDC(None) };
        if hdc.is_invalid() {
            return Err(windows::core::Error::from_win32());
        }

        // SAFETY: valid call, correct reference to bgra buffer
        let scanlines = unsafe {
            GetDIBits(
                hdc,
                icon_info.hbmColor,
                0,
                height,
                Some(bgra.as_mut_ptr() as *mut c_void),
                &mut bi,
                DIB_RGB_COLORS,
            )
        };
        // SAFETY: valid device context
        let _ = unsafe { DeleteDC(hdc) };

        if scanlines != height as i32 {
            return Err(windows::core::Error::from_win32());
        }

        Ok(IconPixels {
            size: PxSize::new(Px(width as _), Px(height as _)),
            bgra: bgra.finish_blocking()?,
        })
    }

    let icon = get_stock_icon_buffers(SHSTOCKICONID(id))?;
    let mut icon = icon.into_iter();
    if let Some(p) = icon.next() {
        let primary = ImageSource::from_data(
            p.bgra,
            ImageDataFormat::Bgra8 {
                size: p.size,
                density: None,
                original_color_type: ColorType::BGRA8,
            },
        );
        let entries: Vec<_> = icon
            .map(|p| {
                let entry = ImageSource::from_data(
                    p.bgra,
                    ImageDataFormat::Bgra8 {
                        size: p.size,
                        density: None,
                        original_color_type: ColorType::BGRA8,
                    },
                );
                (ImageEntryKind::Reduced { synthetic: false }, entry)
            })
            .collect();

        if entries.is_empty() {
            Ok(primary)
        } else {
            Ok(ImageSource::Entries {
                primary: Box::new(primary),
                entries,
            })
        }
    } else {
        Err(io::Error::new(io::ErrorKind::NotFound, format!("icon {id} not found")))
    }
}

macro_rules! name_to_id {
    ($($name:tt => $CONST:ident,)+) => {
/// Map a name to an [stock icon id].
///
/// The names are the words from the const names, lowercase, dash separated, e.g: `SIID_DOCNOASSOC` is named `"doc-no-assoc"`,
/// `SIID_FOLDER` is named `"folder"`. The name can optionally begin with the `"windows/stock/"` prefix, e.g: `"windows/stock/folder"`.
///
/// The [`ICONS`] provider resolves prefixed names with normal priority, without prefix only as fallback.
///
/// | name | sample |
/// |------|--------|
$(
#[doc = concat!("| ", $name, " | ![", stringify!($CONST), "](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/images/", stringify!($CONST), ".png)")]
)+
///
/// [stock icon id]: https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ne-shellapi-shstockiconid
/// [`ICONS`]: struct@zng_wgt::ICONS
pub fn name_to_id(name: &str) -> Option<i32> {
    let i = NAMES.binary_search_by_key(&name, |(n, _)| n).ok()?;
    Some(NAMES[i].1)
}

/// Icon name/id map.
///
/// The names do not contain the `"windows/stock/"` prefix. The names are sorted.
#[cfg(windows)]
pub static NAMES: &[(&str, i32)] = &[
    $(($name, windows::Win32::UI::Shell::$CONST.0),)+
];

/// Icon name/id map.
///
/// This map only contains values on Windows builds.
#[cfg(not(windows))]
pub static NAMES: &[(&str, i32)] = &[];

    };
}
name_to_id! {
    "application" => SIID_APPLICATION,
    "audio-files" => SIID_AUDIOFILES,
    "auto-list" => SIID_AUTOLIST,
    "clustered-drive" => SIID_CLUSTEREDDRIVE,
    "delete" => SIID_DELETE,
    "desktop-pc" => SIID_DESKTOPPC,
    "device-audio-player" => SIID_DEVICEAUDIOPLAYER,
    "device-camera" => SIID_DEVICECAMERA,
    "device-cell-phone" => SIID_DEVICECELLPHONE,
    "device-video-camera" => SIID_DEVICEVIDEOCAMERA,
    "doc-assoc" => SIID_DOCASSOC,
    "doc-no-assoc" => SIID_DOCNOASSOC,
    "drive-3.5" => SIID_DRIVE35,
    "drive-5.25" => SIID_DRIVE525,
    "drive-bd" => SIID_DRIVEBD,
    "drive-cd" => SIID_DRIVECD,
    "drive-dvd" => SIID_DRIVEDVD,
    "drive-fixed" => SIID_DRIVEFIXED,
    "drive-hd-dvd" => SIID_DRIVEHDDVD,
    "drive-net" => SIID_DRIVENET,
    "drive-net-disabled" => SIID_DRIVENETDISABLED,
    "drive-ram" => SIID_DRIVERAM,
    "drive-remove" => SIID_DRIVEREMOVE,
    "drive-unknown" => SIID_DRIVEUNKNOWN,
    "error" => SIID_ERROR,
    "find" => SIID_FIND,
    "folder" => SIID_FOLDER,
    "folder-back" => SIID_FOLDERBACK,
    "folder-front" => SIID_FOLDERFRONT,
    "folder-open" => SIID_FOLDEROPEN,
    "help" => SIID_HELP,
    "image-files" => SIID_IMAGEFILES,
    "info" => SIID_INFO,
    "internet" => SIID_INTERNET,
    "key" => SIID_KEY,
    "link" => SIID_LINK,
    "lock" => SIID_LOCK,
    "media-audio-dvd" => SIID_MEDIAAUDIODVD,
    "media-bd-r" => SIID_MEDIABDR,
    "media-bd-re" => SIID_MEDIABDRE,
    "media-bd-rom" => SIID_MEDIABDROM,
    "media-blank-cd" => SIID_MEDIABLANKCD,
    "media-blu-ray" => SIID_MEDIABLURAY,
    "media-cd-audio" => SIID_MEDIACDAUDIO,
    "media-cd-audio-plus" => SIID_MEDIACDAUDIOPLUS,
    "media-cd-burn" => SIID_MEDIACDBURN,
    "media-cd-r" => SIID_MEDIACDR,
    "media-cd-rom" => SIID_MEDIACDROM,
    "media-cd-rw" => SIID_MEDIACDRW,
    "media-compact-flash" => SIID_MEDIACOMPACTFLASH,
    "media-dvd" => SIID_MEDIADVD,
    "media-dvd-plus-r" => SIID_MEDIADVDPLUSR,
    "media-dvd-plus-rw" => SIID_MEDIADVDPLUSRW,
    "media-dvd-r" => SIID_MEDIADVDR,
    "media-dvd-ram" => SIID_MEDIADVDRAM,
    "media-dvd-rom" => SIID_MEDIADVDROM,
    "media-dvd-rw" => SIID_MEDIADVDRW,
    "media-enhanced-cd" => SIID_MEDIAENHANCEDCD,
    "media-enhanced-dvd" => SIID_MEDIAENHANCEDDVD,
    "media-hd-dvd" => SIID_MEDIAHDDVD,
    "media-hd-dvd-r" => SIID_MEDIAHDDVDR,
    "media-hd-dvd-ram" => SIID_MEDIAHDDVDRAM,
    "media-hd-dvd-rom" => SIID_MEDIAHDDVDROM,
    "media-movie-dvd" => SIID_MEDIAMOVIEDVD,
    "media-smart-media" => SIID_MEDIASMARTMEDIA,
    "media-svcd" => SIID_MEDIASVCD,
    "media-vcd" => SIID_MEDIAVCD,
    "mixed-files" => SIID_MIXEDFILES,
    "mobile-pc" => SIID_MOBILEPC,
    "my-network" => SIID_MYNETWORK,
    "network-connect" => SIID_NETWORKCONNECT,
    "printer" => SIID_PRINTER,
    "printer-fax" => SIID_PRINTERFAX,
    "printer-fax-net" => SIID_PRINTERFAXNET,
    "printer-file" => SIID_PRINTERFILE,
    "printer-net" => SIID_PRINTERNET,
    "recycler" => SIID_RECYCLER,
    "recycler-full" => SIID_RECYCLERFULL,
    "rename" => SIID_RENAME,
    "server" => SIID_SERVER,
    "server-share" => SIID_SERVERSHARE,
    "settings" => SIID_SETTINGS,
    "share" => SIID_SHARE,
    "shield" => SIID_SHIELD,
    "slow-file" => SIID_SLOWFILE,
    "software" => SIID_SOFTWARE,
    "stack" => SIID_STACK,
    "stuffed-folder" => SIID_STUFFEDFOLDER,
    "users" => SIID_USERS,
    "video-files" => SIID_VIDEOFILES,
    "warning" => SIID_WARNING,
    "world" => SIID_WORLD,
    "zip-file" => SIID_ZIPFILE,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_sorted() {
        let mut names: Vec<_> = NAMES.iter().map(|(n, _)| n).collect();
        names.sort();
        for (expected, (actual, _)) in names.into_iter().zip(NAMES) {
            assert_eq!(expected, actual);
        }
    }
}
