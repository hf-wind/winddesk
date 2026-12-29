//! A bounded, user-scoped credential store. Call from a single serialized writer.
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MAX_PLAINTEXT: usize = 64 * 1024;
const MAX_CIPHERTEXT: usize = 128 * 1024;
const MAGIC: &[u8] = b"WINDDESK-DPAPI\x01";

/// Errors intentionally contain no OS error strings, paths, or serialized data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    UnsupportedPlatform,
    InvalidPath,
    Io,
    TooLarge,
    Serialization,
    Corrupt,
    Encryption,
    Decryption,
}
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnsupportedPlatform => {
                "Secure credential storage is unavailable on this platform."
            }
            Self::InvalidPath => "The credential storage location is invalid.",
            Self::Io => "The credential store could not be accessed.",
            Self::TooLarge => "The stored credential record exceeds its size limit.",
            Self::Serialization => "The credential record could not be encoded.",
            Self::Corrupt => "The credential store is unreadable or has an unsupported format.",
            Self::Encryption => "Windows could not protect the credential record.",
            Self::Decryption => "Windows could not unlock the credential record.",
        })
    }
}
impl std::error::Error for StoreError {}

/// This path must be chosen by trusted application code (normally LocalAppData).
/// It is not a user-editable path. A single actor must serialize read/modify/write.
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn parent(&self) -> Result<&Path, StoreError> {
        if !self.path.is_absolute() || self.path.file_name().is_none() {
            return Err(StoreError::InvalidPath);
        }
        self.path.parent().ok_or(StoreError::InvalidPath)
    }

    pub fn save<T: Serialize>(&self, value: &T) -> Result<(), StoreError> {
        let parent = self.parent()?;
        // A capped writer avoids materializing an arbitrarily large record.
        let mut plain = Plain::default();
        if serde_json::to_writer(&mut plain, value).is_err() {
            return Err(if plain.overflow {
                StoreError::TooLarge
            } else {
                StoreError::Serialization
            });
        }
        let encrypted = platform::protect(&plain.bytes)?;
        if encrypted.len() > MAX_CIPHERTEXT {
            return Err(StoreError::TooLarge);
        }
        // Do not create any directory or plaintext file until encryption succeeds.
        fs::create_dir_all(parent).map_err(|_| StoreError::Io)?;
        check_directory(parent)?;
        check_existing_file(&self.path)?;
        let temp_path = parent.join(format!(".winddesk-{}.tmp", Uuid::new_v4()));
        let mut temp = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp_path)
            .map_err(|_| StoreError::Io)?;
        let guard = TempFile(temp_path);
        let write_result = temp
            .write_all(MAGIC)
            .and_then(|_| temp.write_all(&encrypted))
            .and_then(|_| temp.sync_all());
        drop(temp);
        write_result.map_err(|_| StoreError::Io)?;
        platform::replace(&guard.0, &self.path)?;
        // The original temporary path no longer exists after the atomic move.
        Ok(())
    }

    pub fn load<T: DeserializeOwned>(&self) -> Result<Option<T>, StoreError> {
        let parent = self.parent()?;
        if !check_existing_file(&self.path)? {
            return Ok(None);
        }
        check_directory(parent)?;
        let file = platform::open_existing(&self.path)?;
        let metadata = file.metadata().map_err(|_| StoreError::Io)?;
        if !metadata.is_file() || platform::is_reparse(&metadata) {
            return Err(StoreError::InvalidPath);
        }
        let limit = (MAX_CIPHERTEXT + MAGIC.len()) as u64;
        if metadata.len() > limit {
            return Err(StoreError::TooLarge);
        }
        let mut data = Vec::new();
        file.take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|_| StoreError::Io)?;
        if data.len() as u64 > limit {
            return Err(StoreError::TooLarge);
        }
        let cipher = data
            .strip_prefix(MAGIC)
            .filter(|part| !part.is_empty())
            .ok_or(StoreError::Corrupt)?;
        let plain = platform::unprotect(cipher)?;
        serde_json::from_slice(&plain.bytes)
            .map(Some)
            .map_err(|_| StoreError::Corrupt)
    }

    pub fn delete(&self) -> Result<(), StoreError> {
        let parent = self.parent()?;
        if !check_existing_file(&self.path)? {
            return Ok(());
        }
        check_directory(parent)?;
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(StoreError::Io),
        }
    }
}

fn check_directory(path: &Path) -> Result<(), StoreError> {
    let meta = fs::symlink_metadata(path).map_err(|_| StoreError::Io)?;
    if !meta.is_dir() || platform::is_reparse(&meta) {
        return Err(StoreError::InvalidPath);
    }
    Ok(())
}

fn check_existing_file(path: &Path) -> Result<bool, StoreError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && !platform::is_reparse(&meta) => Ok(true),
        Ok(_) => Err(StoreError::InvalidPath),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(StoreError::Io),
    }
}

struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Best-effort wiping of crate-owned plaintext scratch buffers. The caller owns
/// and is responsible for the lifetime of the decrypted Rust record itself.
fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        // A volatile write is not optimized out as an unused store.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}
struct Plain {
    bytes: Vec<u8>,
    overflow: bool,
}
impl Default for Plain {
    fn default() -> Self {
        // No reallocation of the serialized secret while writing.
        Self {
            bytes: Vec::with_capacity(MAX_PLAINTEXT),
            overflow: false,
        }
    }
}
impl Drop for Plain {
    fn drop(&mut self) {
        wipe(&mut self.bytes);
    }
}
impl Write for Plain {
    fn write(&mut self, input: &[u8]) -> io::Result<usize> {
        if input.len() > MAX_PLAINTEXT.saturating_sub(self.bytes.len()) {
            self.overflow = true;
            return Err(io::Error::other("record too large"));
        }
        self.bytes.extend_from_slice(input);
        Ok(input.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        os::windows::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
        },
        slice,
    };
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
            Storage::FileSystem::{
                MoveFileExW, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
                MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
            },
        },
    };

    // Domain separation only; this is a public constant, not an encryption key.
    const ENTROPY: &[u8] = b"WindDesk/credential-store/1";

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr().cast_mut(),
        }
    }

    // DPAPI's output allocation is owned by the caller and must use LocalFree.
    #[derive(Default)]
    struct DpapiOutput(CRYPT_INTEGER_BLOB);
    impl DpapiOutput {
        fn read(&self, max: usize) -> Result<&[u8], StoreError> {
            let len = self.0.cbData as usize;
            if len > max {
                return Err(StoreError::TooLarge);
            }
            if self.0.pbData.is_null() || len == 0 {
                return Err(StoreError::Corrupt);
            }
            // SAFETY: API success allocated cbData bytes at pbData, owned by self.
            Ok(unsafe { slice::from_raw_parts(self.0.pbData, len) })
        }
    }
    impl Drop for DpapiOutput {
        fn drop(&mut self) {
            if !self.0.pbData.is_null() {
                // SAFETY: allocation and reported length belong to DPAPI.
                let bytes =
                    unsafe { slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize) };
                wipe(bytes);
                let _ = unsafe { LocalFree(Some(HLOCAL(self.0.pbData.cast()))) };
            }
        }
    }

    pub(super) fn protect(plain: &[u8]) -> Result<Vec<u8>, StoreError> {
        if plain.is_empty() || plain.len() > MAX_PLAINTEXT {
            return Err(StoreError::TooLarge);
        }
        let input = blob(plain);
        let entropy = blob(ENTROPY);
        let mut output = DpapiOutput::default();
        // SAFETY: input and entropy are valid for the synchronous call. Neither
        // the UI nor CRYPTPROTECT_LOCAL_MACHINE flag is enabled.
        unsafe {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output.0,
            )
        }
        .map_err(|_| StoreError::Encryption)?;
        Ok(output.read(MAX_CIPHERTEXT)?.to_vec())
    }

    pub(super) fn unprotect(cipher: &[u8]) -> Result<Plain, StoreError> {
        if cipher.is_empty() || cipher.len() > MAX_CIPHERTEXT {
            return Err(StoreError::TooLarge);
        }
        let input = blob(cipher);
        let entropy = blob(ENTROPY);
        let mut output = DpapiOutput::default();
        // SAFETY: the slices outlive this synchronous call; DPAPI owns output.
        unsafe {
            CryptUnprotectData(
                &input,
                None,
                Some(&entropy),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output.0,
            )
        }
        .map_err(|_| StoreError::Decryption)?;
        Ok(Plain {
            bytes: output.read(MAX_PLAINTEXT)?.to_vec(),
            overflow: false,
        })
    }

    pub(super) fn is_reparse(meta: &fs::Metadata) -> bool {
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
    }
    pub(super) fn open_existing(path: &Path) -> Result<File, StoreError> {
        OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(path)
            .map_err(|_| StoreError::Io)
    }

    fn wide(path: &Path) -> Result<Vec<u16>, StoreError> {
        let mut chars: Vec<u16> = path.as_os_str().encode_wide().collect();
        if chars.contains(&0) {
            return Err(StoreError::InvalidPath);
        }
        chars.push(0);
        Ok(chars)
    }
    pub(super) fn replace(from: &Path, to: &Path) -> Result<(), StoreError> {
        let source = wide(from)?;
        let target = wide(to)?;
        // SAFETY: both are nul-terminated wide strings, held until the call ends.
        // Same-directory move avoids copying across volumes. The old file is
        // replaced atomically and Windows is asked to flush the move.
        unsafe {
            MoveFileExW(
                PCWSTR(source.as_ptr()),
                PCWSTR(target.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(|_| StoreError::Io)
    }
}

#[cfg(not(windows))]
mod platform {
    use super::*;
    pub(super) fn protect(_: &[u8]) -> Result<Vec<u8>, StoreError> {
        Err(StoreError::UnsupportedPlatform)
    }
    pub(super) fn unprotect(_: &[u8]) -> Result<Plain, StoreError> {
        Err(StoreError::UnsupportedPlatform)
    }
    pub(super) fn replace(_: &Path, _: &Path) -> Result<(), StoreError> {
        Err(StoreError::UnsupportedPlatform)
    }
    pub(super) fn open_existing(_: &Path) -> Result<File, StoreError> {
        Err(StoreError::UnsupportedPlatform)
    }
    pub(super) fn is_reparse(metadata: &fs::Metadata) -> bool {
        metadata.file_type().is_symlink()
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};
    #[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct TestRecord {
        token: String,
        next_sequence: u64,
    }
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("winddesk-store-test-{}", Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
        fn store(&self) -> Store {
            Store::new(self.0.join("inside").join("credential.dat"))
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            // Only remove the exact test files/directories created here.
            let _ = fs::remove_file(self.0.join("inside").join("credential.dat"));
            let _ = fs::remove_dir(self.0.join("inside"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    fn record(sequence: u64) -> TestRecord {
        TestRecord {
            token: "test-only-not-real-token-0e2fdb288a".into(),
            next_sequence: sequence,
        }
    }
    #[test]
    fn absent_and_delete_are_idempotent() {
        let scratch = Scratch::new();
        let store = scratch.store();
        assert_eq!(store.load::<TestRecord>().unwrap(), None);
        store.delete().unwrap();
        store.save(&record(1)).unwrap();
        store.delete().unwrap();
        store.delete().unwrap();
        assert_eq!(store.load::<TestRecord>().unwrap(), None);
    }
    #[test]
    fn encrypted_roundtrip_and_replace() {
        let scratch = Scratch::new();
        let store = scratch.store();
        let record = record(1);
        store.save(&record).unwrap();
        let blob = fs::read(&store.path).unwrap();
        assert!(blob.starts_with(MAGIC));
        assert!(!blob
            .windows(record.token.len())
            .any(|s| s == record.token.as_bytes()));
        assert_eq!(store.load::<TestRecord>().unwrap(), Some(record));
        let next = super::tests::record(72);
        store.save(&next).unwrap();
        assert_eq!(store.load::<TestRecord>().unwrap(), Some(next));
        assert_eq!(
            fs::read_dir(store.path.parent().unwrap()).unwrap().count(),
            1
        );
    }
    #[test]
    fn tampering_fails_without_fallback() {
        let scratch = Scratch::new();
        let store = scratch.store();
        store.save(&record(1)).unwrap();
        let mut blob = fs::read(&store.path).unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 0x80;
        fs::write(&store.path, blob).unwrap();
        assert!(store.load::<TestRecord>().is_err());
    }
    #[test]
    fn size_bounds_do_not_replace_valid_record() {
        let scratch = Scratch::new();
        let store = scratch.store();
        store.save(&record(1)).unwrap();
        assert_eq!(
            store.save(&"x".repeat(MAX_PLAINTEXT + 1)),
            Err(StoreError::TooLarge)
        );
        assert_eq!(store.load::<TestRecord>().unwrap(), Some(record(1)));
        fs::write(&store.path, vec![0u8; MAX_CIPHERTEXT + MAGIC.len() + 1]).unwrap();
        assert_eq!(store.load::<TestRecord>(), Err(StoreError::TooLarge));
    }
    #[test]
    fn wrong_format_returns_safe_error() {
        let scratch = Scratch::new();
        let store = scratch.store();
        store.save(&record(1)).unwrap();
        fs::write(&store.path, b"{\"token\":\"must-not-load-plaintext\"}").unwrap();
        assert_eq!(store.load::<TestRecord>(), Err(StoreError::Corrupt));
    }
}
