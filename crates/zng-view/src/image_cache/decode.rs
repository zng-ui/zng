#![cfg_attr(not(feature = "_image_any"), allow(unused))]

#[cfg(feature = "_image_any")]
use crate::image_cache::ImageHeader;
use crate::image_cache::ResizerCache;
use crate::image_cache::dyn_image::IpcDynamicImage;
use crate::image_cache::{ImageCache, RawLoadedImg};
use image::ImageDecoder as _;
#[cfg(feature = "_image_any")]
use std::io::{Read as _, Seek as _, SeekFrom};
use zng_task::channel::IpcBytesMut;
#[cfg(feature = "_image_any")]
use zng_task::channel::IpcReadBlocking;
use zng_txt::ToTxt as _;
use zng_txt::Txt;
use zng_unit::PxDensityUnits as _;
use zng_unit::{Px, PxDensity2d, PxSize};
use zng_view_api::image::ImageDataFormat;
use zng_view_api::image::ImageEntryKind;
use zng_view_api::image::ImageMaskMode;

#[cfg(not(feature = "_image_any"))]
use crate::image_cache::lcms2;

#[derive(Clone, Copy)]
pub(crate) enum ContainerFormat {
    Image(image::ImageFormat),
    #[cfg(feature = "image_cur")]
    Cur,
}
impl ContainerFormat {
    fn from_extension(ext: &str) -> Option<ContainerFormat> {
        match image::ImageFormat::from_extension(ext) {
            Some(f) => Some(ContainerFormat::Image(f)),
            #[cfg(feature = "image_cur")]
            None if ext == "cur" => Some(ContainerFormat::Cur),
            _ => None,
        }
    }

    fn from_mime_type(t: &str) -> Option<ContainerFormat> {
        match image::ImageFormat::from_mime_type(t) {
            Some(f) => Some(ContainerFormat::Image(f)),
            #[cfg(feature = "image_cur")]
            None if t == "x-win-bitmap" => Some(ContainerFormat::Cur),
            _ => None,
        }
    }

    fn name(&self) -> Txt {
        match self {
            ContainerFormat::Image(image_format) => {
                let ext = image_format.extensions_str()[0];
                super::FORMATS
                    .iter()
                    .find(|f| f.file_extensions_iter().any(|e| e == ext))
                    .map(|f| f.display_name.clone())
                    .unwrap_or_else(|| zng_txt::formatx!("{image_format:?}"))
            }
            #[cfg(feature = "image_cur")]
            ContainerFormat::Cur => Txt::from_static("CUR"),
        }
    }
}

impl ImageCache {
    /// Guess and verify the image format and get entries sorted by kind and size.
    #[cfg(feature = "_image_any")]
    pub(super) fn decode_container(
        fmt: &ImageDataFormat,
        data: &mut IpcReadBlocking,
    ) -> Result<(ContainerFormat, Vec<(usize, ImageEntryKind)>), Txt> {
        let maybe_fmt = match fmt {
            ImageDataFormat::FileExtension(ext) => ContainerFormat::from_extension(ext.as_str()),
            ImageDataFormat::MimeType(t) => t.strip_prefix("image/").and_then(ContainerFormat::from_mime_type),
            ImageDataFormat::Unknown => None,
            ImageDataFormat::Bgra8 { .. } => unreachable!(),
            ImageDataFormat::A8 { .. } => unreachable!(),
            _ => None,
        };

        let fmt = match maybe_fmt {
            Some(f) => f,
            None => {
                // try magic number matching
                let mut magic = vec![];
                data.by_ref().take(24).read_to_end(&mut magic).map_err(|e| e.to_txt())?;
                match super::FORMATS.iter().find(|f| f.matches_magic(&magic)).and_then(|f| {
                    f.file_extensions_iter()
                        .next()
                        .and_then(ContainerFormat::from_extension)
                        .or_else(|| f.media_types().next().and_then(|t| ContainerFormat::from_mime_type(&t)))
                }) {
                    Some(f) => f,
                    None => {
                        // try image crate magic number matching, in case an update added format?
                        data.seek(SeekFrom::Start(0)).map_err(|e| e.to_txt())?;

                        let guess = image::ImageReader::new(&mut *data).with_guessed_format().map_err(|e| e.to_txt())?;
                        match guess.format() {
                            Some(f) => ContainerFormat::Image(f),
                            None => {
                                let hex = std::fmt::from_fn(|f| {
                                    for b in &magic {
                                        write!(f, "{:02x}", b)?;
                                    }
                                    Ok(())
                                });
                                return Err(zng_txt::formatx!("unknown format, no match for first 24 bytes: {hex}"));
                            }
                        }
                    }
                }
            }
        };

        let mut retry_as_unknown = None;
        #[cfg_attr(not(feature = "image_cur"), allow(irrefutable_let_patterns))]
        if let ContainerFormat::Image(f) = fmt
            && let Err(e) = image::ImageReader::with_format(&mut *data, f).into_decoder()
            && let image::ImageError::Decoding(_) = &e
            && maybe_fmt.is_some()
        {
            // decoder error, try fallback to Unknown
            retry_as_unknown = Some(e);
        }
        data.seek(SeekFrom::Start(0)).map_err(|e| e.to_txt())?;
        if let Some(e) = retry_as_unknown {
            if let Ok(r) = Self::decode_container(&ImageDataFormat::Unknown, data) {
                return Ok(r);
            }
            return Err(e.to_txt());
        }

        #[cfg(any(feature = "image_ico", feature = "image_cur"))]
        {
            #[allow(unused)]
            let mut matches = false;
            #[cfg(feature = "image_ico")]
            {
                matches = matches!(fmt, ContainerFormat::Image(image::ImageFormat::Ico));
            }
            #[cfg(feature = "image_cur")]
            {
                matches |= matches!(fmt, ContainerFormat::Cur);
            }
            if matches && let Ok(ico) = ico::IconDir::read(&mut *data) {
                // largest entry is the `Page` others are `Reduced`.
                let mut entry_sizes: Vec<_> = ico.entries().iter().enumerate().map(|(i, e)| (i, e.width() * e.height())).collect();
                entry_sizes.sort_by_key(|t| t.1);
                entry_sizes.reverse();
                let mut first = true;
                let entries = entry_sizes
                    .into_iter()
                    .map(|(i, _)| {
                        (
                            i,
                            if std::mem::take(&mut first) {
                                ImageEntryKind::Page
                            } else {
                                ImageEntryKind::Reduced { synthetic: false }
                            },
                        )
                    })
                    .collect();
                return Ok((fmt, entries));
            }
        }
        match fmt {
            #[cfg(feature = "image_tiff")]
            ContainerFormat::Image(image::ImageFormat::Tiff) => {
                if let Ok(mut tiff) = tiff::decoder::Decoder::new(data) {
                    let mut r = vec![];

                    let mut index = 0usize;
                    let mut page_count = 0u16;
                    loop {
                        let new_subfile_type = tiff.get_tag_u32(tiff::tags::Tag::NewSubfileType).unwrap_or(0);
                        let kind = if (new_subfile_type & 0x1) != 0 {
                            ImageEntryKind::Reduced { synthetic: false }
                        } else {
                            ImageEntryKind::Page
                        };
                        let page_number = match tiff.get_tag_u16_vec(tiff::tags::Tag::Unknown(297)) {
                            Ok(v) => v[0], // value is (page_n, total_pages)
                            _ => page_count,
                        };
                        if let ImageEntryKind::Page = &kind {
                            page_count += 1;
                        }

                        let area = tiff.dimensions().map(|(w, h)| w * h).unwrap_or(0);

                        r.push((index, page_number, kind, area));

                        if tiff.next_image().is_err() {
                            break;
                        }

                        index += 1;
                    }

                    r.sort_by(|a, b| {
                        // page_number
                        a.1.cmp(&b.1)
                            .then_with(|| {
                                // entry kind, page first
                                a.2.cmp(&b.2)
                            })
                            .then_with(|| {
                                // area size, larger first
                                b.2.cmp(&a.2)
                            })
                    });

                    let r = r.into_iter().map(|(i, _, k, _)| (i, k)).collect();

                    return Ok((fmt, r));
                }
            }
            _ => (),
        }

        Ok((fmt, vec![(0, ImageEntryKind::Page)]))
    }

    #[cfg(feature = "_image_any")]
    pub(super) fn decode_metadata(data: &mut IpcReadBlocking, fmt: ContainerFormat, entry: usize) -> Result<ImageHeader, Txt> {
        // multi entry containers
        match fmt {
            #[cfg(feature = "image_ico")]
            ContainerFormat::Image(image::ImageFormat::Ico) => return Self::decode_metadata_ico(data, entry),
            #[cfg(feature = "image_cur")]
            ContainerFormat::Cur => return Self::decode_metadata_ico(data, entry),
            #[cfg(feature = "image_tiff")]
            ContainerFormat::Image(image::ImageFormat::Tiff) => return Self::decode_metadata_tiff(data, entry),
            #[cfg(feature = "image_avif")]
            ContainerFormat::Image(image::ImageFormat::Avif) => return Self::decode_metadata_avif(data, entry),
            _ => {
                debug_assert_eq!(entry, 0);
                let _ = entry;
            }
        }
        let format_name = fmt.name();

        // single entry containers
        let fmt = match fmt {
            ContainerFormat::Image(image_format) => image_format,
            #[cfg(feature = "image_cur")]
            ContainerFormat::Cur => unreachable!(),
        };

        let mut density = None;

        // metadata patches
        #[cfg(feature = "image_png")]
        let mut png_gamma = None;
        #[cfg(feature = "image_png")]
        let mut png_chromaticities = None;
        match fmt {
            #[cfg(feature = "image_jpeg")]
            image::ImageFormat::Jpeg => {
                // jpeg built-in density
                density = crate::image_cache::dyn_image::jpeg_density(&mut *data);
                data.seek(SeekFrom::Start(0)).map_err(|e| e.to_txt())?;
            }
            #[cfg(feature = "image_png")]
            image::ImageFormat::Png => {
                // png built-in density and color management
                let d = png::Decoder::new_with_limits(&mut *data, png::Limits { bytes: usize::MAX });
                let d = d.read_info().map_err(|e| e.to_txt())?;
                let info = d.info();
                if let Some(d) = info.pixel_dims {
                    match d.unit {
                        png::Unit::Unspecified => {}
                        png::Unit::Meter => {
                            use zng_unit::PxDensity;

                            density = Some(PxDensity2d::new(
                                PxDensity::new_ppm(d.xppu as f32),
                                PxDensity::new_ppm(d.yppu as f32),
                            ));
                        }
                    }
                }
                png_gamma = info.gama_chunk;
                png_chromaticities = info.chrm_chunk;
                data.seek(SeekFrom::Start(0)).map_err(|e| e.to_txt())?;
            }
            _ => {}
        }
        let mut decoder = image::ImageReader::with_format(&mut *data, fmt).into_decoder().unwrap();

        // metadata generalized by image crate
        let og_color_type = decoder.original_color_type();
        let (mut w, mut h) = decoder.dimensions();
        let mut orientation = decoder.orientation().unwrap_or(NoTransforms);
        let mut icc_profile = None;

        // exif fallback
        if (density.is_none() || matches!(orientation, NoTransforms))
            && let Ok(Some(e)) = decoder.exif_metadata()
        {
            Self::decode_exif_metadata(e, &mut orientation, &mut density);
        }

        #[cfg(feature = "image_meta_exif")]
        let exif = decoder.exif_metadata().ok().flatten();

        // color profile
        if let Ok(Some(icc)) = decoder.icc_profile() {
            icc_profile = Self::parse_icc(icc);
        }
        #[cfg(feature = "image_png")]
        if icc_profile.is_none() {
            // PNG has some color management metadata, convert to standard
            icc_profile = crate::util::png_color_metadata_to_icc(png_gamma, png_chromaticities);
        }

        use image::metadata::Orientation::*;
        if matches!(orientation, Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH) {
            std::mem::swap(&mut w, &mut h)
        }

        Ok(ImageHeader {
            size: PxSize::new(Px(w as i32), Px(h as i32)),
            orientation,
            density,
            icc_profile,
            #[cfg(feature = "image_meta_exif")]
            exif,
            og_color_type,
            #[cfg(feature = "image_cur")]
            cur_hotspot: None,
            format_name,
        })
    }

    #[cfg(any(feature = "image_ico", feature = "image_cur"))]
    fn decode_metadata_ico(data: &mut IpcReadBlocking, entry: usize) -> Result<ImageHeader, Txt> {
        let ico = ico::IconDir::read(data).map_err(|e| e.to_txt())?;

        let entry = &ico.entries()[entry];
        let r = if entry.is_png() {
            use std::io;
            use zng_task::channel::IpcBytes;

            let png = IpcBytes::from_slice_blocking(entry.data()).map_err(|e| e.to_txt())?;
            let mut png = IpcReadBlocking::Bytes(io::Cursor::new(png));
            Self::decode_metadata(&mut png, ContainerFormat::Image(image::ImageFormat::Png), 0)?
        } else {
            ImageHeader {
                size: PxSize::new(Px(entry.width() as _), Px(entry.height() as _)),
                orientation: image::metadata::Orientation::NoTransforms,
                density: None,
                #[cfg(feature = "image_meta_exif")]
                exif: None,
                icc_profile: None,
                og_color_type: image::ExtendedColorType::Rgba8,
                #[cfg(feature = "image_cur")]
                cur_hotspot: None,
                format_name: Txt::from_static("ICO"),
            }
        };

        #[cfg(feature = "image_cur")]
        if let Some((x, y)) = entry.cursor_hotspot() {
            use zng_unit::PxPoint;

            let x = (x as u32).min(entry.width());
            let y = (y as u32).min(entry.height());
            let mut r = r;
            r.cur_hotspot = Some(PxPoint::new(Px(x as _), Px(y as _)));
            return Ok(r);
        }

        Ok(r)
    }
    #[cfg(feature = "image_tiff")]
    fn decode_metadata_tiff(data: &mut IpcReadBlocking, entry: usize) -> Result<ImageHeader, Txt> {
        let mut tiff = tiff::decoder::Decoder::new(data).map_err(|e| e.to_txt())?;
        tiff.seek_to_image(entry).map_err(|e| e.to_txt())?;
        let (w, h) = tiff.dimensions().map_err(|e| e.to_txt())?;
        let color_type = crate::image_cache::dyn_image::tiff_color_type(&mut tiff).map_err(|e| e.to_txt())?;
        let orientation = crate::image_cache::dyn_image::tiff_orientation(&mut tiff).map_err(|e| e.to_txt())?;
        let density = crate::image_cache::dyn_image::tiff_density(&mut tiff);
        let icc_profile = crate::image_cache::dyn_image::tiff_icc_profile(&mut tiff).and_then(Self::parse_icc);
        #[cfg(feature = "image_meta_exif")]
        let exif = crate::image_cache::dyn_image::tiff_exif(&mut tiff).map_err(|e| e.to_txt())?;

        Ok(ImageHeader {
            size: PxSize::new(Px(w as _), Px(h as _)),
            orientation,
            density,
            icc_profile,
            #[cfg(feature = "image_meta_exif")]
            exif,
            og_color_type: color_type.into(),
            #[cfg(feature = "image_cur")]
            cur_hotspot: None,
            format_name: Txt::from_static("TIFF"),
        })
    }

    #[cfg(feature = "image_tiff")]
    fn decode_metadata_avif(data: &mut IpcReadBlocking, _entry: usize) -> Result<ImageHeader, Txt> {
        use image::ExtendedColorType;
        use oxideav_avif::AvifPixelFormat;
        use std::io;

        let full_data = data.read_to_bytes().map_err(|e| e.to_txt())?;
        let avif = oxideav_avif::info(&full_data).map_err(|e| e.to_txt())?;
        let inspect = oxideav_avif::inspect(&full_data);

        let exif = if avif.has_exif
            && let Ok(info) = &inspect
            && let Some(id) = info.exif_item_id
        {
            oxideav_avif::inspect::item_payload_bytes(&full_data, id).ok()
        } else {
            None
        };
        let mut orientation = image::metadata::Orientation::NoTransforms;
        let mut density = None;
        if let Some(exif) = exif.clone() {
            Self::decode_exif_metadata(exif, &mut orientation, &mut density);
        }

        let icc_profile = if avif.has_icc
            && let Ok(info) = inspect
            && let Some(c) = info.colour
            && let oxideav_avif::Colr::Icc(icc) = c
        {
            Self::parse_icc(icc)
        } else {
            None
        };
        *data = IpcReadBlocking::Bytes(io::Cursor::new(full_data));
        Ok(ImageHeader {
            size: PxSize::new(Px(avif.width as _), Px(avif.height as _)),
            orientation: image::metadata::Orientation::NoTransforms,
            density: None,
            icc_profile,
            og_color_type: match &avif.format {
                AvifPixelFormat::Gray8 => ExtendedColorType::L8,
                AvifPixelFormat::Ya8 => ExtendedColorType::La8,

                AvifPixelFormat::Yuv420P | AvifPixelFormat::Yuv422P | AvifPixelFormat::Yuv444P => ExtendedColorType::Rgb8,

                AvifPixelFormat::Yuva420P | AvifPixelFormat::Yuva422P | AvifPixelFormat::Yuva444P => ExtendedColorType::Rgba8,

                AvifPixelFormat::Gray10Le | AvifPixelFormat::Gray12Le => ExtendedColorType::L16,
                AvifPixelFormat::Ya16Le => ExtendedColorType::La16,

                AvifPixelFormat::Yuv420P10Le
                | AvifPixelFormat::Yuv422P10Le
                | AvifPixelFormat::Yuv444P10Le
                | AvifPixelFormat::Yuv420P12Le
                | AvifPixelFormat::Yuv422P12Le
                | AvifPixelFormat::Yuv444P12Le => ExtendedColorType::Rgb16,

                AvifPixelFormat::Yuva420P10Le
                | AvifPixelFormat::Yuva422P10Le
                | AvifPixelFormat::Yuva444P10Le
                | AvifPixelFormat::Yuva420P12Le
                | AvifPixelFormat::Yuva422P12Le
                | AvifPixelFormat::Yuva444P12Le => ExtendedColorType::Rgba16,
                _ => ExtendedColorType::Unknown(avif.bit_depth),
            },
            #[cfg(feature = "image_meta_exif")]
            exif,
            #[cfg(feature = "image_cur")]
            cur_hotspot: None,
            format_name: Txt::from_static("AVIF"),
        })
    }

    /// Replace non-default orientation and density with exif values
    #[cfg(feature = "_image_any")]
    fn decode_exif_metadata(exif: Vec<u8>, orientation: &mut image::metadata::Orientation, density: &mut Option<PxDensity2d>) {
        use exif::Tag;
        if let Ok(exif) = exif::Reader::new().read_raw(exif) {
            if matches!(*orientation, image::metadata::Orientation::NoTransforms)
                && let Some(o) = exif.get_field(Tag::Orientation, exif::In::PRIMARY)
                && let Some(o) = o.value.get_uint(0)
                && let Some(o) = image::metadata::Orientation::from_exif(o.min(255) as u8)
            {
                *orientation = o;
            }

            if density.is_none()
                && let Some(unit) = exif.get_field(Tag::ResolutionUnit, exif::In::PRIMARY)
                && let Some(x) = exif.get_field(Tag::XResolution, exif::In::PRIMARY)
                && let Some(y) = exif.get_field(Tag::YResolution, exif::In::PRIMARY)
                && let exif::Value::Rational(x) = &x.value
                && let exif::Value::Rational(y) = &y.value
            {
                let x = x[0].to_f32();
                let y = y[0].to_f32();
                match unit.value.get_uint(0) {
                    // inches
                    Some(2) => *density = Some(PxDensity2d::new(x.ppi(), y.ppi())),
                    // centimeters
                    Some(3) => *density = Some(PxDensity2d::new(x.ppcm(), y.ppcm())),
                    _ => {}
                }
            }
        }
    }

    #[cfg(feature = "_image_any")]
    fn parse_icc(icc: Vec<u8>) -> Option<lcms2::Profile> {
        match lcms2::Profile::new_icc(&icc) {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::error!("error parsing ICC profile, {e}");
                None
            }
        }
    }

    #[cfg(feature = "_image_any")]
    pub(super) fn decode_image(
        buf: &mut IpcReadBlocking,
        format: ContainerFormat,
        entry: usize,
        downscale: Option<PxSize>,
    ) -> image::ImageResult<IpcDynamicImage> {
        IpcDynamicImage::decode(buf, format, entry, downscale)
    }

    pub(super) fn convert_decoded(
        image: IpcDynamicImage,
        mask: Option<ImageMaskMode>,
        density: Option<PxDensity2d>,
        icc_profile: Option<&lcms2::Profile>,
        downscale: Option<PxSize>,
        orientation: image::metadata::Orientation,
        resizer_cache: &ResizerCache,
    ) -> std::io::Result<RawLoadedImg> {
        use IpcDynamicImage::*;

        let mut is_opaque = true;
        let size = image.dimensions();
        let pixels_len = size.0 as usize * size.1 as usize;

        let mut pixels = match image {
            ImageLuma8(img) => {
                let raw = img.into_raw();
                if mask.is_some() {
                    is_opaque = !raw.iter().any(|&a| a < 255);
                    raw
                } else {
                    let mut bgra = IpcBytesMut::new_blocking(pixels_len * 4)?;
                    for (p, l) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(raw.iter().copied()) {
                        p.copy_from_slice(&[l, l, l, 255])
                    }
                    bgra
                }
            }
            ImageLumaA8(img) => {
                let mut raw = img.into_raw();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::A => {
                            raw.reduce_in_place(|[_, a]| {
                                is_opaque &= a == 255;
                                [a]
                            });
                        }
                        ImageMaskMode::B | ImageMaskMode::G | ImageMaskMode::R | ImageMaskMode::Luminance => {
                            raw.reduce_in_place(|[l, _]| {
                                is_opaque &= l == 255;
                                [l]
                            });
                        }
                        _ => unimplemented!(),
                    }
                    raw
                } else {
                    let mut bgra = IpcBytesMut::new_blocking(pixels_len * 4)?;
                    for (p, la) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(raw.as_chunks::<2>().0) {
                        let a = la[1];
                        is_opaque &= a == 255;

                        let l = la[0] as f32 * a as f32 / 255.0;
                        let l = l as u8;

                        p.copy_from_slice(&[l, l, l, a]);
                    }
                    bgra
                }
            }
            ImageRgb8(img) => {
                let mut raw = img.into_raw();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance | ImageMaskMode::A => {
                            raw.reduce_in_place(|[r, g, b]| {
                                let l = luminance(r, g, b);
                                is_opaque &= l == 255;
                                [l]
                            });
                        }
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.reduce_in_place(|rgb: [u8; 3]| {
                                let c = rgb[channel];
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                    }
                    raw
                } else {
                    let mut bgra = IpcBytesMut::new_blocking(pixels_len * 4)?;
                    for (p, rgb) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(raw.as_chunks::<3>().0) {
                        p.copy_from_slice(&[rgb[2], rgb[1], rgb[0], 255]);
                    }
                    bgra
                }
            }
            ImageRgba8(img) => {
                let mut raw = img.into_raw();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance => {
                            raw.reduce_in_place(|[r, g, b, _]| {
                                let l = luminance(r, g, b);
                                is_opaque &= l == 255;
                                [l]
                            });
                        }
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::A => 3,
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.reduce_in_place(|rgba: [u8; 4]| {
                                let c = rgba[channel];
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                    }
                    raw
                } else {
                    raw.chunks_mut(4).for_each(|c| {
                        let a = c[3];
                        is_opaque &= a == 255;

                        // pre multiply
                        let a = a as f32 / 255.0;
                        c[0..3].iter_mut().for_each(|c| *c = (*c as f32 * a) as u8);

                        // to bgra
                        c.swap(0, 2);
                    });
                    raw
                }
            }
            ImageLuma16(img) => {
                let raw = img.into_raw();
                if mask.is_some() {
                    let mut raw = raw.into_inner();
                    raw.cast_reduce_in_place(|[l]: [u16; 1]| {
                        let l = (l as f32 / u16::MAX as f32 * 255.0) as u8;
                        is_opaque &= l == 255;
                        [l]
                    });
                    raw
                } else {
                    let mut bgra = IpcBytesMut::new_blocking(pixels_len * 4)?;
                    for (p, l) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(raw.iter().copied()) {
                        let l = (l as f32 / u16::MAX as f32 * 255.0) as u8;
                        p.copy_from_slice(&[l, l, l, 255]);
                    }
                    bgra
                }
            }
            ImageLumaA16(img) => {
                let mut raw = img.into_raw().into_inner();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::A => {
                            raw.cast_reduce_in_place(|[_, a]: [u16; 2]| {
                                is_opaque &= a == u16::MAX;
                                let max = u16::MAX as f32;
                                let l = a as f32 / max * 255.0;
                                [l as u8]
                            });
                        }
                        ImageMaskMode::B | ImageMaskMode::G | ImageMaskMode::R | ImageMaskMode::Luminance => {
                            raw.cast_reduce_in_place(|[l, _]: [u16; 2]| {
                                is_opaque &= l == u16::MAX;
                                let max = u16::MAX as f32;
                                let l = l as f32 / max * 255.0;
                                [l as u8]
                            });
                        }
                        _ => unimplemented!(),
                    }
                } else {
                    raw.cast_reduce_in_place(|[l, a]: [u16; 2]| {
                        let max = u16::MAX as f32;
                        let l = l as f32 / max;
                        let a = a as f32 / max * 255.0;
                        let l = (l * a) as u8;
                        let a = a as u8;
                        is_opaque &= a == 255;
                        [l, l, l, a]
                    });
                }
                raw
            }
            ImageRgb16(img) => {
                let mut raw = img.into_raw().into_inner();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance | ImageMaskMode::A => {
                            raw.cast_reduce_in_place(|[r, g, b]: [u16; 3]| {
                                let c = luminance_16(r, g, b);
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.cast_reduce_in_place(|rgb: [u16; 3]| {
                                let c = rgb[channel];
                                let c = (c as f32 / u16::MAX as f32 * 255.0) as u8;
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                    }
                } else {
                    let to_u8 = 255.0 / u16::MAX as f32;
                    raw.cast_reduce_in_place(|[r, g, b]: [u16; 3]| {
                        [(b as f32 * to_u8) as u8, (g as f32 * to_u8) as u8, (r as f32 * to_u8) as u8, 255]
                    });
                }
                raw
            }
            ImageRgba16(img) => {
                let mut raw = img.into_raw().into_inner();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance => {
                            raw.cast_reduce_in_place(|[r, g, b, _]: [u16; 4]| {
                                let c = luminance_16(r, g, b);
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::A => 3,
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.cast_reduce_in_place(|rgb: [u16; 3]| {
                                let c = rgb[channel];
                                let c = (c as f32 / u16::MAX as f32 * 255.0) as u8;
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                    }
                } else {
                    raw.cast_reduce_in_place(|[r, g, b, a]: [u16; 4]| {
                        let max = u16::MAX as f32;
                        let af = a as f32 / max * 255.0;
                        let a = af as u8;
                        is_opaque &= a == 255;
                        [
                            (b as f32 / max * af) as u8,
                            (g as f32 / max * af) as u8,
                            (r as f32 / max * af) as u8,
                            a,
                        ]
                    });
                }
                raw
            }
            ImageRgb32F(img) => {
                let mut raw = img.into_raw().into_inner();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance | ImageMaskMode::A => {
                            raw.cast_reduce_in_place(|[r, g, b]: [f32; 3]| {
                                let c = luminance_f32(r, g, b);
                                is_opaque &= c == 255;
                                [c]
                            });
                        }
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.cast_reduce_in_place(|rgb: [f32; 3]| {
                                let c = (rgb[channel] * 255.0).clamp(0.0, 255.0) as u8;
                                is_opaque &= c == 255;
                                [c]
                            })
                        }
                    }
                } else {
                    raw.cast_reduce_in_place(|[r, g, b]: [f32; 3]| {
                        [
                            (b * 255.0).clamp(0.0, 255.0) as u8,
                            (g * 255.0).clamp(0.0, 255.0) as u8,
                            (r * 255.0).clamp(0.0, 255.0) as u8,
                            255,
                        ]
                    });
                }
                raw
            }
            ImageRgba32F(img) => {
                let mut raw = img.into_raw().into_inner();
                if let Some(mask) = mask {
                    match mask {
                        ImageMaskMode::Luminance => raw.cast_reduce_in_place(|[r, g, b, _]: [f32; 4]| {
                            let c = luminance_f32(r, g, b);
                            is_opaque &= c == 255;
                            [c]
                        }),
                        mask => {
                            let channel = match mask {
                                ImageMaskMode::A => 3,
                                ImageMaskMode::B => 2,
                                ImageMaskMode::G => 1,
                                ImageMaskMode::R => 0,
                                _ => unreachable!(),
                            };
                            raw.cast_reduce_in_place(|rgba: [f32; 4]| {
                                let c = (rgba[channel] * 255.0).clamp(0.0, 255.0) as u8;
                                is_opaque &= c == 255;
                                [c]
                            })
                        }
                    }
                } else {
                    raw.cast_reduce_in_place(|[r, g, b, a]: [f32; 4]| {
                        let af = a * 255.0;
                        let a = a.clamp(0.0, 255.0) as u8;
                        is_opaque &= a == 255;
                        [
                            (b * af).clamp(0.0, 255.0) as u8,
                            (g * af).clamp(0.0, 255.0) as u8,
                            (r * af).clamp(0.0, 255.0) as u8,
                            a,
                        ]
                    });
                }
                raw
            }
        };

        #[cfg(feature = "_image_any")]
        if let Some(p) = icc_profile {
            use lcms2::*;
            let srgb = Profile::new_srgb();
            let t = Transform::new(p, PixelFormat::BGRA_8, &srgb, PixelFormat::BGRA_8, Intent::Perceptual).unwrap();
            t.transform_in_place(&mut pixels);
        }
        #[cfg(not(feature = "_image_any"))]
        let _ = (icc_profile, &mut pixels);

        let (mut size, mut pixels) = Self::apply_orientation(orientation, size, mask.is_some(), pixels)?;

        if let Some((s, px)) = Self::downscale_decoded(mask, downscale, resizer_cache, size, &pixels)? {
            size = s;
            pixels = px;
        }

        Ok((
            pixels.finish_blocking()?,
            size,
            density,
            is_opaque,
            mask.is_some(), // is_mask
        ))
    }

    fn apply_orientation(
        orientation: image::metadata::Orientation,
        size: (u32, u32),
        is_mask: bool,
        mut pixels: IpcBytesMut,
    ) -> std::io::Result<(PxSize, IpcBytesMut)> {
        use image::metadata::Orientation::*;
        let size = PxSize::new(Px(size.0 as _), Px(size.1 as _));

        match orientation {
            NoTransforms => Ok((size, pixels)),
            Rotate180 => {
                if is_mask {
                    pixels.reverse();
                } else {
                    pixels.reverse_chunks::<4>();
                }

                Ok((size, pixels))
            }
            FlipHorizontal => {
                if is_mask {
                    let row_len = size.width.0 as usize;
                    for row in pixels.chunks_exact_mut(row_len) {
                        row.reverse();
                    }
                } else {
                    let row_len = size.width.0 as usize * 4;
                    for row in pixels.chunks_exact_mut(row_len) {
                        row.as_chunks_mut::<4>().0.reverse();
                    }
                }
                Ok((size, pixels))
            }
            FlipVertical => {
                let row_len = if is_mask {
                    size.width.0 as usize
                } else {
                    size.width.0 as usize * 4
                };
                pixels.reverse_chunks_dyn(row_len);
                Ok((size, pixels))
            }
            alloc_needed => {
                let mut out = IpcBytesMut::new_blocking(pixels.len())?;
                let out_slice = &mut out[..];

                // iterate using loop tiling for better CPU cache perf
                // map_coords is (x, y) -> (out_x, out_y).

                let width = size.width.0 as usize;
                let height = size.height.0 as usize;
                let out_w = height;
                let out_h = width;
                let bpp = if is_mask { 1 } else { 4 };

                const TILE: usize = 32;
                macro_rules! tiled_rotation {
                    (|$x:ident, $y:ident| $map_coords:expr) => {
                        for y_base in (0..height).step_by(TILE) {
                            for x_base in (0..width).step_by(TILE) {
                                let y_max = (y_base + TILE).min(height);
                                let x_max = (x_base + TILE).min(width);

                                for y in y_base..y_max {
                                    let src_row_start = y * width * bpp;
                                    let src_row = &pixels[src_row_start..src_row_start + width * bpp];

                                    for x in x_base..x_max {
                                        let (out_x, out_y) = {
                                            let $x = x;
                                            let $y = y;
                                            $map_coords
                                        };

                                        let src_offset = x * bpp;
                                        let dst_offset = (out_y * out_w + out_x) * bpp;

                                        out_slice[dst_offset..dst_offset + bpp].copy_from_slice(&src_row[src_offset..src_offset + bpp]);
                                    }
                                }
                            }
                        }
                    };
                }
                match alloc_needed {
                    Rotate90 => tiled_rotation!(|x, y| (out_w - 1 - y, x)),
                    Rotate270 => tiled_rotation!(|x, y| (y, out_h - 1 - x)),
                    Rotate90FlipH => tiled_rotation!(|x, y| (y, x)),
                    Rotate270FlipH => tiled_rotation!(|x, y| (out_w - 1 - y, out_h - 1 - x)),
                    _ => unreachable!(),
                }

                Ok((PxSize::new(size.height, size.width), out))
            }
        }
    }

    pub(super) fn convert_bgra8_to_mask(
        size: PxSize,
        bgra8: &[u8],
        mask: ImageMaskMode,
        density: Option<PxDensity2d>,
        downscale: Option<PxSize>,
        resizer_cache: &ResizerCache,
    ) -> std::io::Result<RawLoadedImg> {
        let mut a = IpcBytesMut::new_blocking(bgra8.len() / 4)?;
        let mut is_opaque = true;
        match mask {
            ImageMaskMode::Luminance => {
                for (p, bgra) in a.iter_mut().zip(bgra8.as_chunks::<4>().0) {
                    let c = luminance(bgra[2], bgra[1], bgra[0]);
                    is_opaque &= c == 255;
                    *p = c;
                }
            }
            mask => {
                let channel = match mask {
                    ImageMaskMode::A => 3,
                    ImageMaskMode::B => 0,
                    ImageMaskMode::G => 1,
                    ImageMaskMode::R => 2,
                    _ => unreachable!(),
                };
                for (p, bgra) in a.iter_mut().zip(bgra8.as_chunks::<4>().0) {
                    let c = bgra[channel];
                    is_opaque &= c == 255;
                    *p = c;
                }
            }
        }

        let mut size = size;
        if let Some((s, px)) = Self::downscale_decoded(Some(mask), downscale, resizer_cache, size, &a)? {
            size = s;
            a = px;
        }

        Ok((
            a.finish_blocking()?,
            size,
            density,
            is_opaque,
            true, // is_mask
        ))
    }
    pub(super) fn convert_bgra8_to_mask_in_place(
        size: PxSize,
        mut raw: IpcBytesMut,
        mask: ImageMaskMode,
        density: Option<PxDensity2d>,
        downscale: Option<PxSize>,
        resizer_cache: &ResizerCache,
    ) -> std::io::Result<RawLoadedImg> {
        let mut is_opaque = true;
        match mask {
            ImageMaskMode::Luminance => {
                raw.reduce_in_place(|[b, g, r, _]: [u8; 4]| {
                    let c = luminance(r, g, b);
                    is_opaque &= c == 255;
                    [c]
                });
            }
            mask => {
                let channel = match mask {
                    ImageMaskMode::A => 3,
                    ImageMaskMode::B => 0,
                    ImageMaskMode::G => 1,
                    ImageMaskMode::R => 2,
                    _ => unreachable!(),
                };
                raw.reduce_in_place(|bgra: [u8; 4]| {
                    let c = bgra[channel];
                    is_opaque &= c == 255;
                    [c]
                });
            }
        }

        let mut size = size;
        if let Some((s, px)) = Self::downscale_decoded(Some(mask), downscale, resizer_cache, size, &raw)? {
            size = s;
            raw = px;
        }

        Ok((
            raw.finish_blocking()?,
            size,
            density,
            is_opaque,
            true, // is_mask
        ))
    }

    pub(super) fn convert_a8_to_bgra8(
        size: PxSize,
        a8: &[u8],
        density: Option<PxDensity2d>,
        downscale: Option<PxSize>,
        resizer_cache: &ResizerCache,
    ) -> std::io::Result<RawLoadedImg> {
        let mut bgra = IpcBytesMut::new_blocking(a8.len() * 4)?;
        for (p, &l) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(a8) {
            p.copy_from_slice(&[l, l, l, 255])
        }

        let mut size = size;
        if let Some((s, px)) = Self::downscale_decoded(None, downscale, resizer_cache, size, &bgra)? {
            size = s;
            bgra = px;
        }

        Ok((
            bgra.finish_blocking()?,
            size,
            density,
            true,  // is_opaque
            false, // is_mask
        ))
    }

    pub(super) fn downscale_decoded(
        mask: Option<ImageMaskMode>,
        downscale: Option<PxSize>,
        resizer_cache: &ResizerCache,
        source_size: PxSize,
        pixels: &[u8],
    ) -> std::io::Result<Option<(PxSize, IpcBytesMut)>> {
        if let Some(dest_size) = downscale
            && source_size.min(dest_size) != source_size
        {
            let dest_buf = super::fast_downscale(resizer_cache, mask.is_some(), source_size, pixels, dest_size);
            return Ok(dest_buf.map(|b| (dest_size, b)));
        }

        Ok(None)
    }
}

fn luminance(r: u8, g: u8, b: u8) -> u8 {
    let r = r as f32 / 255.0;
    let g = g as f32 / 255.0;
    let b = b as f32 / 255.0;

    let l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    (l * 255.0) as u8
}

fn luminance_16(r: u16, g: u16, b: u16) -> u8 {
    let max = u16::MAX as f32;
    let r = r as f32 / max;
    let g = g as f32 / max;
    let b = b as f32 / max;

    let l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    (l * 255.0) as u8
}

fn luminance_f32(r: f32, g: f32, b: f32) -> u8 {
    let l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    (l * 255.0).clamp(0.0, 255.0) as u8
}
