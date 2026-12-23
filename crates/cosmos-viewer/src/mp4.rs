//! Writes an MP4 video (H.264) with the encoder that Windows has: Media
//! Foundation's Sink Writer. The file grows in memory, so that nothing is left
//! on the disk if it is given up, and a full disk is an ordinary error of
//! whoever saves it.
//!
//! The N editions of Windows come without Media Foundation, so its libraries
//! are loaded when a video is started and not with the program.

/// Pictures in a second of video.
pub const FPS: u32 = 60;

/// Shown when there is nothing to write a video with.
#[cfg(windows)]
pub const NO_ENCODER: &str = "This Windows has no video encoder. The N editions need Microsoft's \
                              Media Feature Pack.";
#[cfg(not(windows))]
pub const NO_ENCODER: &str = "Saving a video works on Windows only.";

#[cfg(windows)]
pub use media::{Mp4, videos_folder};

/// A video that cannot be written here.
#[cfg(not(windows))]
pub struct Mp4;

#[cfg(not(windows))]
impl Mp4 {
    pub fn new(_size: (u32, u32), _bits: u32) -> Result<Self, String> {
        Err(NO_ENCODER.into())
    }

    pub fn add(&mut self, _nv12: &[u8]) -> Result<(), String> {
        Err(NO_ENCODER.into())
    }

    pub fn finish(self) -> Result<Vec<u8>, String> {
        Err(NO_ENCODER.into())
    }
}

#[cfg(not(windows))]
pub fn videos_folder() -> Option<std::path::PathBuf> {
    None
}

/// Bytes of a picture that [`to_nv12`] makes.
pub fn picture_bytes(size: (u32, u32)) -> usize {
    (size.0 * size.1 * 3 / 2) as usize
}

/// Convert a picture of the screen's colours, four bytes a pixel in rows of
/// `row` bytes, to what a video holds: the brightness of every pixel, then the
/// colour of every four (BT.709, 16 to 235). `blue_first` as in BGRA.
pub fn to_nv12(picture: &[u8], row: usize, size: (u32, u32), blue_first: bool, out: &mut Vec<u8>) {
    let (w, h) = (size.0 as usize, size.1 as usize);
    assert!(w.is_multiple_of(2) && h.is_multiple_of(2) && row >= 4 * w);
    out.resize(picture_bytes(size), 0);
    let (luma, colour) = out.split_at_mut(w * h);
    let (r, b) = if blue_first { (2, 0) } else { (0, 2) };
    // In 65536ths.
    let line = |from: &[u8], to: &mut [u8]| {
        for (p, y) in from.as_chunks::<4>().0.iter().zip(to) {
            let (r, g, b) = (p[r] as u32, p[1] as u32, p[b] as u32);
            *y = ((11_966 * r + 40_254 * g + 4_064 * b + (16 << 16) + (1 << 15)) >> 16) as u8;
        }
    };
    let two_lines = |from: &[u8], luma: &mut [u8], colour: &mut [u8]| {
        let (top, bottom) = from.split_at(row);
        let (first, second) = luma.split_at_mut(w);
        line(&top[..4 * w], first);
        line(&bottom[..4 * w], second);
        let quads = top[..4 * w].as_chunks::<8>().0;
        let below = bottom[..4 * w].as_chunks::<8>().0;
        for ((t, u), c) in quads.iter().zip(below).zip(colour.as_chunks_mut::<2>().0) {
            let sum = |k: usize| t[k] as i32 + t[k + 4] as i32 + u[k] as i32 + u[k + 4] as i32;
            let (r, g, b) = (sum(r), sum(1), sum(b));
            let round = (128 << 18) + (1 << 17);
            c[0] = ((-6_596 * r - 22_189 * g + 28_784 * b + round) >> 18) as u8;
            c[1] = ((28_784 * r - 26_145 * g - 2_639 * b + round) >> 18) as u8;
        }
    };
    // In a few strips at once: this is most of the work of a picture.
    let lines = (h / 2).div_ceil(4);
    std::thread::scope(|threads| {
        let strips = picture
            .chunks(2 * row * lines)
            .zip(luma.chunks_mut(2 * w * lines));
        for ((from, luma), colour) in strips.zip(colour.chunks_mut(w * lines)) {
            threads.spawn(move || {
                let pairs = from.chunks(2 * row).zip(luma.chunks_mut(2 * w));
                for ((from, luma), colour) in pairs.zip(colour.chunks_mut(w)) {
                    two_lines(from, luma, colour);
                }
            });
        }
    });
}

/// The part of an MP4 file at the start of `bytes`: its name, how long its own
/// head is, and all of it.
fn part(bytes: &[u8]) -> Option<([u8; 4], usize, &[u8])> {
    let number = |at: usize| Some(u32::from_be_bytes(*bytes.get(at..)?.first_chunk()?) as usize);
    let name = *bytes.get(4..)?.first_chunk()?;
    let (head, len) = match number(0)? {
        1 => (16, number(8)? << 32 | number(12)?),
        len => (8, len),
    };
    (len >= head).then_some(())?;
    Some((name, head, bytes.get(..len)?))
}

/// Put the index of an MP4 file before its pictures, so that a browser can start
/// it before all of it is there. Media Foundation writes it last; asked to
/// write it first into memory, it spoils the file. A file that is not as
/// expected stays as it is.
fn index_first(file: Vec<u8>) -> Vec<u8> {
    let mut parts = Vec::new();
    let mut rest = &file[..];
    while !rest.is_empty() {
        let Some((name, _, all)) = part(rest) else {
            return file;
        };
        parts.push((name, all));
        rest = &rest[all.len()..];
    }
    let place = |name: &[u8; 4]| parts.iter().position(|p| p.0 == *name);
    let (Some(pictures), Some(index)) = (place(b"mdat"), place(b"moov")) else {
        return file;
    };
    if index < pictures {
        return file;
    }
    let mut moved = parts.remove(index).1.to_vec();
    let by = moved.len() as u32;
    if shift_pictures(&mut moved, by).is_none() {
        return file;
    }
    parts.insert(pictures, (*b"moov", &moved));
    parts.iter().flat_map(|p| p.1).copied().collect()
}

/// Tell the index `moov` that the pictures now start `by` bytes later.
fn shift_pictures(all: &mut [u8], by: u32) -> Option<()> {
    let (name, head, whole) = part(all)?;
    let len = whole.len();
    match &name {
        b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" => {
            let mut at = head;
            while at < len {
                let inner = part(&all[at..len])?.2.len();
                shift_pictures(&mut all[at..at + inner], by)?;
                at += inner;
            }
        }
        // Version, count, and where each run of pictures starts.
        b"stco" => {
            for start in all[head + 8..].as_chunks_mut::<4>().0 {
                *start = u32::from_be_bytes(*start).checked_add(by)?.to_be_bytes();
            }
        }
        // For files over 4 GB, which no clip is.
        b"co64" => return None,
        _ => {}
    }
    Some(())
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod media {
    use super::{FPS, NO_ENCODER, index_first, picture_bytes};
    use std::ffi::c_void;
    use windows::Win32::Media::MediaFoundation::*;
    use windows::Win32::System::Com::{
        COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IStream,
        STREAM_SEEK_END, STREAM_SEEK_SET,
    };
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows::Win32::UI::Shell::{
        FOLDERID_Videos, KF_FLAG_DEFAULT, SHCreateMemStream, SHGetKnownFolderPath,
    };
    use windows::core::{GUID, HRESULT, Interface, PCWSTR, s, w};

    /// The player's Videos folder, wherever they have moved it.
    pub fn videos_folder() -> Option<std::path::PathBuf> {
        // SAFETY: on success Windows gives a string that ends with a null, which
        // is copied before it is given back.
        unsafe {
            let path = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
            let copy = path.to_hstring().to_os_string();
            CoTaskMemFree(Some(path.as_ptr().cast()));
            Some(copy.into())
        }
    }

    /// `COM` for this thread, and Media Foundation for the program, while it lives.
    struct Session(Library);

    /// Where a function puts what it makes.
    type Place = *mut *mut c_void;
    type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
    type Shutdown = unsafe extern "system" fn() -> HRESULT;
    type Make = unsafe extern "system" fn(Place) -> HRESULT;
    type MakeAttributes = unsafe extern "system" fn(Place, u32) -> HRESULT;
    type MakeBuffer = unsafe extern "system" fn(u32, Place) -> HRESULT;
    type OnStream = unsafe extern "system" fn(*mut c_void, Place) -> HRESULT;
    type MakeWriter = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, Place) -> HRESULT;

    /// The functions of Media Foundation, once it is loaded.
    #[derive(Clone, Copy)]
    struct Library {
        startup: Startup,
        shutdown: Shutdown,
        attributes: MakeAttributes,
        media_type: Make,
        sample: Make,
        buffer: MakeBuffer,
        on_stream: OnStream,
        writer: MakeWriter,
    }

    /// The function `name` of a library, as the type it has.
    macro_rules! function {
        ($library:expr, $name:expr, $type:ty) => {{
            // SAFETY: the type is that of the function in Microsoft's headers,
            // which the `windows` crate gives the same way.
            let found = unsafe { GetProcAddress($library, $name) }?;
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $type>(found) }
        }};
    }

    impl Library {
        /// `None` on a Windows without it.
        fn load() -> Option<Self> {
            let library = |name: PCWSTR| {
                // SAFETY: a system library, never unloaded.
                unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()
            };
            let platform = library(w!("mfplat.dll"))?;
            let readwrite = library(w!("mfreadwrite.dll"))?;
            Some(Self {
                startup: function!(platform, s!("MFStartup"), Startup),
                shutdown: function!(platform, s!("MFShutdown"), Shutdown),
                attributes: function!(platform, s!("MFCreateAttributes"), MakeAttributes),
                media_type: function!(platform, s!("MFCreateMediaType"), Make),
                sample: function!(platform, s!("MFCreateSample"), Make),
                buffer: function!(platform, s!("MFCreateMemoryBuffer"), MakeBuffer),
                on_stream: function!(platform, s!("MFCreateMFByteStreamOnStream"), OnStream),
                writer: function!(readwrite, s!("MFCreateSinkWriterFromURL"), MakeWriter),
            })
        }
    }

    /// What `make` puts into the place it is given.
    ///
    /// # Safety
    ///
    /// On success `make` must store an owned pointer to a `T`.
    unsafe fn made<T: Interface>(
        make: impl FnOnce(*mut *mut c_void) -> HRESULT,
    ) -> windows::core::Result<T> {
        let mut place = std::ptr::null_mut();
        make(&mut place).ok()?;
        // SAFETY: as the caller promises.
        Ok(unsafe { T::from_raw(place) })
    }

    impl Session {
        fn start() -> Result<Self, String> {
            let library = Library::load().ok_or(NO_ENCODER)?;
            // SAFETY: matched by the calls in `drop`, on this same thread, because
            // a session is not `Send`.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED)
                    .ok()
                    .map_err(|e| failed("start", &e))?;
                if let Err(e) = (library.startup)(MF_VERSION, MFSTARTUP_LITE).ok() {
                    CoUninitialize();
                    return Err(failed("start", &e));
                }
            }
            Ok(Self(library))
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            // SAFETY: undoes `start`. Everything made since is gone by now: see the
            // order of the fields of `Mp4`.
            unsafe {
                let _ = (self.0.shutdown)();
                CoUninitialize();
            }
        }
    }

    fn failed(what: &str, e: &windows::core::Error) -> String {
        format!("Windows could not {what} the video: {e}")
    }

    /// A video being written. It stays on the thread that made it.
    pub struct Mp4 {
        writer: IMFSinkWriter,
        file: IStream,
        stream: u32,
        size: (u32, u32),
        pictures: u64,
        /// Last, so that it ends after the rest.
        session: Session,
    }

    impl Mp4 {
        /// Start a video of this size, both sides even, at [`FPS`] with about
        /// `bits` a second.
        ///
        /// Windows' own encoder makes it, on the processor. It took half a
        /// millisecond a picture at 1080p where this was written, it is the same on
        /// every computer, and it leaves the graphics card alone.
        pub fn new(size: (u32, u32), bits: u32) -> Result<Self, String> {
            let session = Session::start()?;
            // SAFETY: every pointer passed is a live object or a constant.
            unsafe { Self::set_up(session, size, bits) }
        }

        unsafe fn set_up(session: Session, size: (u32, u32), bits: u32) -> Result<Self, String> {
            let lib = session.0;
            let err = |e: windows::core::Error| failed("start", &e);
            unsafe {
                let attributes = || made::<IMFAttributes>(|p| (lib.attributes)(p, 8)).map_err(err);
                let options = attributes()?;
                let container = &MFTranscodeContainerType_MPEG4;
                options
                    .SetGUID(&MF_TRANSCODE_CONTAINERTYPE, container)
                    .map_err(err)?;
                // Media Foundation refuses a stream from CreateStreamOnHGlobal, which
                // does not say that it can be written to.
                let file = SHCreateMemStream(None).ok_or("not enough memory for the video")?;
                let bytes: IMFByteStream =
                    made(|p| (lib.on_stream)(file.as_raw(), p)).map_err(err)?;
                let writer: IMFSinkWriter =
                    made(|p| (lib.writer)(PCWSTR::null(), bytes.as_raw(), options.as_raw(), p))
                        .map_err(err)?;

                let kind = |format: &GUID| -> windows::core::Result<IMFMediaType> {
                    let t: IMFMediaType = made(|p| (lib.media_type)(p))?;
                    let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                    t.SetGUID(&MF_MT_SUBTYPE, format)?;
                    t.SetUINT64(&MF_MT_FRAME_SIZE, pair(size.0, size.1))?;
                    t.SetUINT64(&MF_MT_FRAME_RATE, pair(FPS, 1))?;
                    t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                    for (key, value) in [
                        (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0),
                        // What `to_nv12` makes. Without this players guess.
                        (MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0),
                        (MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0),
                        (MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0),
                        (MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0),
                    ] {
                        t.SetUINT32(&key, value as u32)?;
                    }
                    Ok(t)
                };
                let coded = kind(&MFVideoFormat_H264).map_err(err)?;
                let high = eAVEncH264VProfile_High.0 as u32;
                for (key, value) in [(MF_MT_AVG_BITRATE, bits), (MF_MT_MPEG2_PROFILE, high)] {
                    coded.SetUINT32(&key, value).map_err(err)?;
                }
                let stream = writer.AddStream(&coded).map_err(err)?;
                let plain = kind(&MFVideoFormat_NV12).map_err(err)?;
                let how = attributes()?;
                // As many bits for each second, and settled picture by picture: with a
                // freer hand, or when it may look ahead, the encoder gave the first
                // second of a busy ring sixteen times its share. That clip had 43 MB,
                // and the rest of it looked poor.
                let even = eAVEncCommonRateControlMode_CBR.0 as u32;
                for (key, value) in [
                    (CODECAPI_AVEncCommonRateControlMode, even),
                    (CODECAPI_AVLowLatencyMode, 1),
                    (CODECAPI_AVEncCommonMeanBitRate, bits),
                    // Out of 100. Above this it takes three times as long and does
                    // not look better.
                    (CODECAPI_AVEncCommonQualityVsSpeed, 66),
                    // A player can jump to every second.
                    (CODECAPI_AVEncMPVGOPSize, FPS),
                ] {
                    how.SetUINT32(&key, value).map_err(err)?;
                }
                // Some encoders refuse wishes that others grant.
                writer
                    .SetInputMediaType(stream, &plain, &how)
                    .or_else(|_| writer.SetInputMediaType(stream, &plain, None))
                    .map_err(err)?;
                writer.BeginWriting().map_err(err)?;
                Ok(Self {
                    writer,
                    file,
                    stream,
                    size,
                    pictures: 0,
                    session,
                })
            }
        }

        /// Add a picture that [`to_nv12`] has made. Waits if the encoder is behind.
        pub fn add(&mut self, nv12: &[u8]) -> Result<(), String> {
            assert_eq!(nv12.len(), picture_bytes(self.size));
            // In units of 100 ns, without the error adding up.
            let time = |k: u64| (k * 10_000_000 / FPS as u64) as i64;
            let (from, to) = (time(self.pictures), time(self.pictures + 1));
            self.pictures += 1;
            let lib = self.session.0;
            let len = nv12.len() as u32;
            // SAFETY: the locked buffer has room for `len` bytes until it is
            // unlocked.
            unsafe {
                let write = || {
                    let buffer: IMFMediaBuffer = made(|p| (lib.buffer)(len, p))?;
                    let mut place = std::ptr::null_mut();
                    buffer.Lock(&mut place, None, None)?;
                    std::ptr::copy_nonoverlapping(nv12.as_ptr(), place, nv12.len());
                    buffer.Unlock()?;
                    buffer.SetCurrentLength(len)?;
                    let sample: IMFSample = made(|p| (lib.sample)(p))?;
                    sample.AddBuffer(&buffer)?;
                    sample.SetSampleTime(from)?;
                    sample.SetSampleDuration(to - from)?;
                    self.writer.WriteSample(self.stream, &sample)
                };
                write().map_err(|e| failed("write", &e))
            }
        }

        /// The finished file.
        pub fn finish(self) -> Result<Vec<u8>, String> {
            let err = |e: windows::core::Error| failed("finish", &e);
            // SAFETY: the vector has room for `len` bytes, and as many are read.
            unsafe {
                self.writer.Finalize().map_err(err)?;
                let mut len = 0;
                self.file
                    .Seek(0, STREAM_SEEK_END, Some(&mut len))
                    .map_err(err)?;
                self.file.Seek(0, STREAM_SEEK_SET, None).map_err(err)?;
                let mut bytes = vec![0u8; len as usize];
                let mut read = 0;
                self.file
                    .Read(bytes.as_mut_ptr().cast(), len as u32, Some(&mut read))
                    .ok()
                    .map_err(err)?;
                bytes.truncate(read as usize);
                Ok(index_first(bytes))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The inside of the first part called `name`, wherever it is.
    fn inside<'a>(bytes: &'a [u8], name: &[u8; 4]) -> &'a [u8] {
        let at = bytes.windows(4).position(|w| w == name).unwrap() - 4;
        let (_, head, all) = part(&bytes[at..]).unwrap();
        &all[head..]
    }

    fn number(bytes: &[u8], at: usize) -> usize {
        u32::from_be_bytes(*bytes[at..].first_chunk().unwrap()) as usize
    }

    #[test]
    fn colours_become_those_of_a_video() {
        let size = (18, 10);
        // Rows are longer than the picture, as the GPU gives them.
        let row = 256;
        let plain = |c: [u8; 3]| {
            let mut v = Vec::new();
            for blue_first in [false, true] {
                let [r, g, b] = c;
                let c = if blue_first {
                    [b, g, r, 9]
                } else {
                    [r, g, b, 9]
                };
                let picture = c.repeat(row / 4 * size.1 as usize);
                let mut out = vec![7; 3];
                to_nv12(&picture, row, size, blue_first, &mut out);
                assert_eq!(out.len(), picture_bytes(size));
                let (y, uv) = out.split_at(180);
                assert!(y.iter().all(|x| *x == y[0]));
                assert!(uv.chunks(2).all(|x| x == &uv[..2]));
                v.push([y[0], uv[0], uv[1]]);
            }
            assert_eq!(v[0], v[1]);
            v[0]
        };
        // From ITU-R BT.709.
        assert_eq!(plain([0, 0, 0]), [16, 128, 128]);
        assert_eq!(plain([255, 255, 255]), [235, 128, 128]);
        assert_eq!(plain([255, 0, 0]), [63, 102, 240]);
        assert_eq!(plain([0, 255, 0]), [173, 42, 26]);
        assert_eq!(plain([0, 0, 255]), [32, 240, 118]);
    }

    /// A ring that glitters all over is hard to compress. The file has the size
    /// that was asked for all the same, and does not spend it at the start.
    #[test]
    fn a_busy_picture_keeps_to_the_size() {
        let size = (640, 360);
        let (bits, seconds) = (1_200_000, 5);
        let Ok(mut v) = Mp4::new(size, bits) else {
            return;
        };
        let mut picture = vec![128u8; picture_bytes(size)];
        let mut x = 1u32;
        for _ in 0..seconds * FPS {
            for p in &mut picture[..(size.0 * size.1) as usize] {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                *p = 60 + (x >> 27) as u8;
            }
            v.add(&picture).unwrap();
        }
        let len = v.finish().unwrap().len() as u64;
        let asked = (bits / 8 * seconds) as u64;
        println!("{len} bytes, asked for {asked}");
        assert!(len < asked * 5 / 4, "{len} bytes, asked for {asked}");
    }

    #[test]
    fn windows_says_where_the_videos_are() {
        let folder = videos_folder();
        assert_eq!(folder.is_some(), cfg!(windows));
        assert!(folder.is_none_or(|f| f.is_absolute() && f.parent().is_some()));
    }

    /// Only on Windows, and not on its N editions.
    #[test]
    fn a_video_is_whole_and_starts_with_its_index() {
        let size = (320, 180);
        let mut v = match Mp4::new(size, 1_000_000) {
            Ok(v) => v,
            Err(e) => {
                assert_eq!(e, NO_ENCODER);
                return;
            }
        };
        let mut nv12 = Vec::new();
        for k in 0..90u32 {
            let pixel = |i: u32| {
                let (x, y) = (i % size.0, i / size.0);
                [(x + 3 * k) as u8, y as u8, (x * y / 16) as u8, 255]
            };
            let picture: Vec<u8> = (0..size.0 * size.1).flat_map(pixel).collect();
            to_nv12(&picture, size.0 as usize * 4, size, false, &mut nv12);
            v.add(&nv12).unwrap();
        }
        let file = v.finish().unwrap();
        let place = |name: &[u8; 4]| file.windows(4).position(|w| w == name).unwrap();
        assert!(place(b"ftyp") < place(b"moov") && place(b"moov") < place(b"mdat"));
        let sizes = inside(&file, b"stsz");
        assert_eq!(number(sizes, 8), 90, "every picture is in it");
        // Its length in its own unit of time: a second and a half.
        let head = inside(&file, b"mvhd");
        let seconds = number(head, 16) as f64 / number(head, 12) as f64;
        assert!((seconds - 1.5).abs() < 0.02, "{seconds} s");
        // The first picture is where the index says: pieces, each after its
        // length, that add up to its size.
        let (mut at, first) = (number(inside(&file, b"stco"), 8), number(sizes, 12));
        let end = at + first;
        while at < end {
            at += 4 + number(&file, at);
        }
        assert_eq!(at, end);
        assert_eq!(index_first(file.clone()), file, "once is enough");
        assert_eq!(index_first(vec![1; 50]), vec![1; 50]);
    }
}
