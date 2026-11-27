#[cfg(target_os = "windows")]
use crate::constants::*;
#[cfg(any(target_os = "windows", test))]
use crate::helpers;
#[cfg(any(target_os = "windows", test))]
use byteorder::{LittleEndian, ReadBytesExt};
#[cfg(any(target_os = "windows", test))]
use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::fs::File;
#[cfg(any(target_os = "windows", test))]
use std::io::{Cursor, Read};
#[cfg(target_os = "windows")]
use std::path::Path;
#[cfg(target_os = "windows")]
use dirs_next::document_dir;
#[cfg(target_os = "windows")]
use winreg::enums::*;
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg(target_os = "windows")]
const MODEL_CACHE_VALUE: &str = "model_cache";

#[cfg(target_os = "windows")]
fn default_model_cache_folder() -> Result<String, String> {
    let documents = document_dir().ok_or("Could not find the Documents folder")?;
    let cache = documents
        .join("GTA San Andreas User Files")
        .join("SAMP")
        .join("cache");
    cache
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| "The Documents folder path is not valid Unicode".to_string())
}

#[cfg(target_os = "windows")]
pub fn get_model_cache_folder() -> Result<String, String> {
    let registry = RegKey::predef(HKEY_CURRENT_USER);
    match registry.open_subkey_with_flags(SAMP_REGISTRY_KEY, KEY_READ) {
        Ok(key) => match key.get_value::<String, _>(MODEL_CACHE_VALUE) {
            Ok(path) if !path.is_empty() => Ok(path),
            Ok(_) => Err("The SA-MP model cache registry value is empty".to_string()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                set_model_cache_folder(default_model_cache_folder()?)
            }
            Err(error) => Err(format!(
                "Could not read the SA-MP model cache folder: {error}"
            )),
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            set_model_cache_folder(default_model_cache_folder()?)
        }
        Err(error) => Err(format!("Could not open the SA-MP registry key: {error}")),
    }
}

#[cfg(target_os = "windows")]
pub fn set_model_cache_folder(folder: String) -> Result<String, String> {
    let folder = folder.trim().replace('/', "\\");
    if folder.is_empty() || folder.contains('\0') || !Path::new(&folder).is_absolute() {
        return Err("Choose an absolute model cache folder path".to_string());
    }
    // samp.dll copies this value into a fixed-size ANSI buffer and appends "\\local".
    if folder.len() > 240 {
        return Err("The model cache folder path is too long for SA-MP".to_string());
    }

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(SAMP_REGISTRY_KEY)
        .map_err(|error| format!("Could not open the SA-MP registry key: {error}"))?;
    key.set_value(MODEL_CACHE_VALUE, &folder)
        .map_err(|error| format!("Could not save the SA-MP model cache folder: {error}"))?;
    Ok(folder)
}

#[cfg(not(target_os = "windows"))]
pub fn get_model_cache_folder() -> Result<String, String> {
    Err("SA-MP model cache settings are only available on Windows".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn set_model_cache_folder(_folder: String) -> Result<String, String> {
    Err("SA-MP model cache settings are only available on Windows".to_string())
}

// Only constructed by the Windows SA-MP registry/favourites reader.
#[cfg(any(target_os = "windows", test))]
#[derive(Serialize, Deserialize)]
pub struct SAMPServerInfo {
    pub ip: String,
    pub port: u32,
    pub name: String,
    pub password: String,
    pub rcon: String,
}

#[cfg(any(target_os = "windows", test))]
#[derive(Serialize, Deserialize)]
pub struct SAMPUserData {
    pub file_id: String,
    pub file_version: u32,
    pub server_count: u32,
    pub favorite_servers: Vec<SAMPServerInfo>,
}

// macOS/Linux: there is no SA-MP registry key. The game lives inside a
// CrossOver/Wine bottle, so probe every bottle for a known GTA SA layout
// and return the first directory that actually contains a game executable.
#[cfg(not(target_os = "windows"))]
pub fn get_gtasa_path() -> String {
    get_gtasa_path_for_bottle("")
}

#[cfg(not(target_os = "windows"))]
pub fn get_gtasa_path_for_bottle(bottle_name: &str) -> String {
    use crate::constants::{BOTTLE_GAME_SUBPATHS, GTA_SA_EXECUTABLES};
    use std::path::{Path, PathBuf};

    let home = match std::env::var("HOME") {
        Ok(h) => h,
        Err(_) => return String::new(),
    };

    let has_game = |dir: &Path| GTA_SA_EXECUTABLES.iter().any(|e| dir.join(e).is_file());
    // Known layouts first, then a bounded walk of drive_c for custom install dirs.
    let find_in = |bottle: &Path| {
        BOTTLE_GAME_SUBPATHS
            .iter()
            .map(|sub| bottle.join(sub))
            .find(|dir| has_game(dir))
            .or_else(|| find_game_dir(&bottle.join("drive_c"), GTA_SA_EXECUTABLES))
            .map(|dir| dir.to_string_lossy().replace('\\', "/"))
    };

    let bottles_root =
        PathBuf::from(&home).join("Library/Application Support/CrossOver/Bottles");

    if !bottle_name.is_empty() {
        let bottle = bottles_root.join(bottle_name);
        if bottle.is_dir() {
            return find_in(&bottle).unwrap_or_default();
        }
        return String::new();
    }

    // Fixed layouts in every bottle beat a search hit, so a stray exe in one
    // bottle can't shadow a standard install in another. Sorted for determinism.
    let mut bottles: Vec<PathBuf> = match std::fs::read_dir(&bottles_root) {
        Ok(entries) => entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(),
        Err(_) => return String::new(),
    };
    bottles.sort();
    bottles
        .iter()
        .flat_map(|b| BOTTLE_GAME_SUBPATHS.iter().map(move |sub| b.join(sub)))
        .find(|dir| has_game(dir))
        .or_else(|| {
            bottles
                .iter()
                .find_map(|b| find_game_dir(&b.join("drive_c"), GTA_SA_EXECUTABLES))
        })
        .map(|dir| dir.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

#[cfg(any(not(target_os = "windows"), test))]
const SEARCH_MAX_DEPTH: usize = 4;
#[cfg(any(not(target_os = "windows"), test))]
const SEARCH_MAX_DIRS: usize = 5000;

// Breadth-first search under `root` (a bottle's drive_c) for the shallowest
// directory holding one of `exe_names`. Skips symlinks and the `windows` /
// `users` trees, stops at SEARCH_MAX_DEPTH levels and SEARCH_MAX_DIRS visited.
#[cfg(any(not(target_os = "windows"), test))]
fn find_game_dir(root: &std::path::Path, exe_names: &[&str]) -> Option<std::path::PathBuf> {
    let mut queue = std::collections::VecDeque::from([(root.to_path_buf(), 0usize)]);
    let mut visited = 0;
    while let Some((dir, depth)) = queue.pop_front() {
        visited += 1;
        if visited > SEARCH_MAX_DIRS {
            break;
        }
        if exe_names.iter().any(|e| dir.join(e).is_file()) {
            return Some(dir);
        }
        if depth >= SEARCH_MAX_DEPTH {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            // file_type() does not follow symlinks.
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if depth == 0 && (name == "windows" || name == "users") {
                continue;
            }
            queue.push_back((entry.path(), depth + 1));
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
pub fn get_nickname() -> String {
    "".to_string()
}

#[cfg(not(target_os = "windows"))]
pub fn get_samp_favorite_list() -> String {
    "[]".to_string()
}

#[cfg(target_os = "windows")]
pub fn get_gtasa_path() -> String {
    let key_result =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(SAMP_REGISTRY_KEY, KEY_READ);

    match key_result {
        Ok(key) => match key.get_value::<String, _>("gta_sa_exe") {
            Ok(path) => path.replace(&format!("\\{}", GTA_SA_EXECUTABLE), ""),
            Err(_) => String::new(),
        },
        Err(_) => String::new(),
    }
}

#[cfg(target_os = "windows")]
pub fn get_gtasa_path_for_bottle(_bottle_name: &str) -> String {
    get_gtasa_path()
}

#[cfg(target_os = "windows")]
pub fn get_nickname() -> String {
    let key_result =
        RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(SAMP_REGISTRY_KEY, KEY_READ);

    match key_result {
        Ok(key) => key.get_value::<String, _>("PlayerName").unwrap_or_default(),
        Err(_) => String::new(),
    }
}

#[cfg(target_os = "windows")]
pub fn get_samp_favorite_list() -> String {
    let mut samp_user_data: SAMPUserData = SAMPUserData {
        file_id: "none".to_string(),
        file_version: 0,
        server_count: 0,
        favorite_servers: Vec::<SAMPServerInfo>::from([]),
    };

    let documents_path = match document_dir() {
        Some(path) => match path.to_str() {
            Some(path_str) => path_str.to_string(),
            None => return serde_json::to_string(&samp_user_data).unwrap_or_default(),
        },
        None => return serde_json::to_string(&samp_user_data).unwrap_or_default(),
    };

    let userdata_path = format!("{}{}", documents_path, SAMP_USERDATA_PATH);

    if Path::new(&userdata_path).exists() {
        let mut file = match File::open(&userdata_path) {
            Ok(f) => f,
            Err(_) => return serde_json::to_string(&samp_user_data).unwrap_or_default(),
        };

        let mut buffer = Vec::new();
        if file.read_to_end(&mut buffer).is_err() {
            return serde_json::to_string(&samp_user_data).unwrap_or_default();
        }
        parse_userdata(&buffer, &mut samp_user_data);
    }

    serde_json::to_string(&samp_user_data).unwrap_or_default()
}

/// Parses USERDATA.DAT (untrusted file) into `data`; stops at the first malformed entry,
/// leaving whatever was read so far.
#[cfg(any(target_os = "windows", test))]
fn parse_userdata(buffer: &[u8], data: &mut SAMPUserData) {
    let mut r = Cursor::new(buffer);

    // Read file header - it's usually "SAMP"
    let mut file_id = [0; 4];
    if r.read_exact(&mut file_id).is_err() {
        return;
    }
    data.file_id = String::from_utf8_lossy(&file_id).to_string();

    data.file_version = match r.read_u32::<LittleEndian>() {
        Ok(version) => version,
        Err(_) => return,
    };
    data.server_count = match r.read_u32::<LittleEndian>() {
        Ok(count) => count,
        Err(_) => return,
    };

    for _ in 0..data.server_count {
        let mut server_info = SAMPServerInfo {
            ip: "".to_string(),
            port: 0,
            name: "".to_string(),
            password: "".to_string(),
            rcon: "".to_string(),
        };

        let ip_len = match r.read_u32::<LittleEndian>() {
            Ok(len) => len,
            Err(_) => break,
        };
        let pos = r.position() as usize;
        let Some(end) = pos.checked_add(ip_len as usize).filter(|e| *e <= buffer.len()) else {
            break;
        };
        let server_ip = buffer[pos..end].to_vec();
        server_info.ip = helpers::decode_buffer(server_ip).0;
        r.set_position(end as u64);

        server_info.port = match r.read_u32::<LittleEndian>() {
            Ok(port) => port,
            Err(_) => break,
        };

        let name_len = match r.read_u32::<LittleEndian>() {
            Ok(len) => len,
            Err(_) => break,
        };
        let pos = r.position() as usize;
        let Some(end) = pos.checked_add(name_len as usize).filter(|e| *e <= buffer.len()) else {
            break;
        };
        let server_name = buffer[pos..end].to_vec();
        server_info.name = helpers::decode_buffer(server_name).0;
        r.set_position(end as u64);

        let password_len = match r.read_u32::<LittleEndian>() {
            Ok(len) => len,
            Err(_) => break,
        };
        if password_len != 0 {
            let pos = r.position() as usize;
            let Some(end) = pos.checked_add(password_len as usize).filter(|e| *e <= buffer.len()) else {
                break;
            };
            let server_password = buffer[pos..end].to_vec();
            server_info.password = helpers::decode_buffer(server_password).0;
            r.set_position(end as u64);
        }

        let rcon_len = match r.read_u32::<LittleEndian>() {
            Ok(len) => len,
            Err(_) => break,
        };
        if rcon_len != 0 {
            let pos = r.position() as usize;
            let Some(end) = pos.checked_add(rcon_len as usize).filter(|e| *e <= buffer.len()) else {
                break;
            };
            let server_rcon = buffer[pos..end].to_vec();
            server_info.rcon = helpers::decode_buffer(server_rcon).0;
            r.set_position(end as u64);
        }

        // Debug output removed for cleaner logging

        data.favorite_servers.push(server_info);
    }
}

#[cfg(test)]
mod tests {
    use super::{find_game_dir, parse_userdata, SAMPUserData, SEARCH_MAX_DEPTH};
    use std::path::PathBuf;

    const EXES: &[&str] = &["gta_sa.exe", "gta-sa.exe"];

    // Temp drive_c with `files` created (relative paths); removed on drop.
    struct TempRoot(PathBuf);
    impl TempRoot {
        fn new(tag: &str, files: &[&str]) -> Self {
            let root = std::env::temp_dir()
                .join(format!("omp-find-{}-{}", tag, std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for f in files {
                let p = root.join(f);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(p, b"").unwrap();
            }
            std::fs::create_dir_all(&root).unwrap();
            TempRoot(root)
        }
    }
    impl Drop for TempRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn found(t: &TempRoot) -> Option<String> {
        find_game_dir(&t.0, EXES).map(|p| {
            p.strip_prefix(&t.0).unwrap().to_string_lossy().into_owned()
        })
    }

    #[test]
    fn find_game_dir_custom_program_files_dir() {
        let t = TempRoot::new("pf", &["Program Files (x86)/Grand Theft Auto San Andreas/gta_sa.exe"]);
        assert_eq!(found(&t).as_deref(), Some("Program Files (x86)/Grand Theft Auto San Andreas"));
    }

    #[test]
    fn find_game_dir_accepts_rerelease_name() {
        let t = TempRoot::new("alt", &["Games/SA/gta-sa.exe"]);
        assert_eq!(found(&t).as_deref(), Some("Games/SA"));
    }

    #[test]
    fn find_game_dir_respects_depth_limit() {
        let deep = format!("{}gta_sa.exe", "d/".repeat(SEARCH_MAX_DEPTH + 1));
        let t = TempRoot::new("deep", &[deep.as_str()]);
        assert_eq!(found(&t), None);
        let ok = format!("{}gta_sa.exe", "d/".repeat(SEARCH_MAX_DEPTH));
        let t = TempRoot::new("deepok", &[ok.as_str()]);
        assert!(found(&t).is_some());
    }

    #[test]
    fn find_game_dir_skips_windows_and_users() {
        let t = TempRoot::new("skip", &["Windows/gta_sa.exe", "users/me/gta-sa.exe"]);
        assert_eq!(found(&t), None);
    }

    fn empty() -> SAMPUserData {
        SAMPUserData {
            file_id: "none".to_string(),
            file_version: 0,
            server_count: 0,
            favorite_servers: Vec::new(),
        }
    }

    fn lp32(v: &mut Vec<u8>, s: &[u8]) {
        v.extend((s.len() as u32).to_le_bytes());
        v.extend_from_slice(s);
    }

    fn one_server() -> Vec<u8> {
        let mut v = b"SAMP".to_vec();
        v.extend(1u32.to_le_bytes());
        v.extend(1u32.to_le_bytes());
        lp32(&mut v, b"127.0.0.1");
        v.extend(7777u32.to_le_bytes());
        lp32(&mut v, b"Test");
        lp32(&mut v, b"pw");
        lp32(&mut v, b"");
        v
    }

    #[test]
    fn parse_userdata_reads_valid_entry() {
        let mut d = empty();
        parse_userdata(&one_server(), &mut d);
        assert_eq!(d.file_id, "SAMP");
        assert_eq!(d.server_count, 1);
        let s = &d.favorite_servers[0];
        assert_eq!((s.ip.as_str(), s.port, s.name.as_str()), ("127.0.0.1", 7777, "Test"));
        assert_eq!((s.password.as_str(), s.rcon.as_str()), ("pw", ""));
    }

    #[test]
    fn parse_userdata_stops_on_truncation() {
        let buf = one_server();
        for cut in 0..buf.len() {
            let mut d = empty();
            parse_userdata(&buf[..cut], &mut d);
            assert!(d.favorite_servers.is_empty(), "entry accepted at cut {cut}");
        }
    }

    #[test]
    fn parse_userdata_huge_lengths_do_not_panic() {
        let header = &one_server()[..12];
        // Length fields in order: ip, name, password, rcon; each set to u32::MAX in turn.
        for field in 0..4 {
            let mut v = header.to_vec();
            for i in 0..4 {
                if i == field {
                    v.extend(u32::MAX.to_le_bytes());
                    v.extend_from_slice(b"xxxx");
                    break;
                }
                lp32(&mut v, b"a");
                if i == 0 {
                    v.extend(7777u32.to_le_bytes());
                }
            }
            let mut d = empty();
            parse_userdata(&v, &mut d);
            assert!(d.favorite_servers.is_empty(), "field {field}");
        }
    }
}
