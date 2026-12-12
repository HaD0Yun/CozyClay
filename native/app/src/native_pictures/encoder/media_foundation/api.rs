//! Load the Media Feature Pack on the export worker only. Static imports
//! would prevent the entire Studio from launching when the pack is absent.
use libloading::os::windows::{Library, LOAD_LIBRARY_SEARCH_SYSTEM32};
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows::core::{Interface, HRESULT};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, IStream, COINIT_MULTITHREADED};

type Raw = *mut c_void;
type Out = *mut Raw;
type Create = unsafe extern "system" fn(Out) -> HRESULT;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Own the two DLL handles and balance startup on the calling thread. The
/// encoder drops all interfaces before this guard.
pub struct Runtime {
    shutdown: Shutdown,
    read_write: Library,
    platform: Library,
    thread: PhantomData<Rc<()>>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            CoUninitialize();
        }
    }
}

/// Each function below pairs the SDK signature with its returned interface.
/// On success we take ownership of the one reference returned by COM.
unsafe fn object<T: Interface>(create: impl FnOnce(Out) -> HRESULT) -> Result<T> {
    let mut raw = null_mut();
    create(&mut raw).ok()?;
    if raw.is_null() {
        return Err("Media Foundation returned an empty interface".into());
    }
    Ok(unsafe { T::from_raw(raw) })
}

impl Runtime {
    pub fn start() -> Result<Self> {
        unsafe {
            let platform = Library::load_with_flags("mfplat.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let read_write =
                Library::load_with_flags("mfreadwrite.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let startup = *platform.get::<Startup>(b"MFStartup\0")?;
            let shutdown = *platform.get::<Shutdown>(b"MFShutdown\0")?;
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            if let Err(e) = startup(MF_VERSION, MFSTARTUP_FULL).ok() {
                CoUninitialize();
                return Err(e.into());
            }
            Ok(Self {
                shutdown,
                read_write,
                platform,
                thread: PhantomData,
            })
        }
    }

    pub fn attributes(&self) -> Result<IMFAttributes> {
        type Attributes = unsafe extern "system" fn(Out, u32) -> HRESULT;
        unsafe {
            let create = self.platform.get::<Attributes>(b"MFCreateAttributes\0")?;
            object(|out| create(out, 3))
        }
    }

    pub fn media_type(&self) -> Result<IMFMediaType> {
        unsafe {
            let create = self.platform.get::<Create>(b"MFCreateMediaType\0")?;
            object(|out| create(out))
        }
    }

    pub fn sample(&self) -> Result<IMFSample> {
        unsafe {
            let create = self.platform.get::<Create>(b"MFCreateSample\0")?;
            object(|out| create(out))
        }
    }

    pub fn buffer(&self, length: u32) -> Result<IMFMediaBuffer> {
        type Buffer = unsafe extern "system" fn(u32, Out) -> HRESULT;
        unsafe {
            let create = self.platform.get::<Buffer>(b"MFCreateMemoryBuffer\0")?;
            object(|out| create(length, out))
        }
    }

    pub fn byte_stream(&self, stream: &IStream) -> Result<IMFByteStream> {
        type Stream = unsafe extern "system" fn(Raw, Out) -> HRESULT;
        unsafe {
            let create = self
                .platform
                .get::<Stream>(b"MFCreateMFByteStreamOnStream\0")?;
            object(|out| create(stream.as_raw(), out))
        }
    }

    pub fn writer(&self, stream: &IMFByteStream, attrs: &IMFAttributes) -> Result<IMFSinkWriter> {
        type Writer = unsafe extern "system" fn(*const u16, Raw, Raw, Out) -> HRESULT;
        unsafe {
            let create = self
                .read_write
                .get::<Writer>(b"MFCreateSinkWriterFromURL\0")?;
            object(|out| create(null(), stream.as_raw(), attrs.as_raw(), out))
        }
    }

    #[cfg(test)]
    pub fn reader(&self, stream: &IMFByteStream) -> Result<IMFSourceReader> {
        type Reader = unsafe extern "system" fn(Raw, Raw, Out) -> HRESULT;
        unsafe {
            let create = self
                .read_write
                .get::<Reader>(b"MFCreateSourceReaderFromByteStream\0")?;
            object(|out| create(stream.as_raw(), null_mut(), out))
        }
    }
}
