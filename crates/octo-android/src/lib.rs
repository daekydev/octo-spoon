use jni::objects::{JClass, JString};
use jni::sys::jboolean;
use jni::JNIEnv;
use octo_core::{classify, inspect_apk, Arch, MemoryBudget};
use octo_engine::{DefaultEngine, Engine, qemu_command, run_elf};
use std::fs::File;
use std::io::BufReader;

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_init(_env: JNIEnv, _class: JClass) {
    let _ = android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    log::info!("OctoSpoon native init");
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_hostArch<'a>(env: JNIEnv<'a>, _class: JClass<'a>) -> JString<'a> {
    let arch = Arch::host();
    let s = format!("{:?}", arch);
    env.new_string(s).unwrap_or_else(|_| env.new_string("Unknown").unwrap())
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_inspectApk<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    path: JString<'a>,
) -> JString<'a> {
    let path: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
    let result = (|| -> Option<String> {
        let f = File::open(&path).ok()?;
        let reader = BufReader::new(f);
        let info = inspect_apk(reader).ok()?;
        let host = Arch::host();
        let engine = DefaultEngine;
        let decision = engine.decide(&info, host);
        let abis: Vec<String> = info.abis.iter().map(|a| format!("{:?}", a)).collect();
        Some(format!(
            "package={};abis={};has64={};has32={};decision={:?};entries={}",
            info.package_name.clone().unwrap_or_default(),
            abis.join(","),
            info.has_64bit,
            info.has_32bit,
            decision,
            info.entry_count
        ))
    })()
    .unwrap_or_default();
    env.new_string(result).unwrap_or_else(|_| env.new_string("").unwrap())
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_compatibility<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    path: JString<'a>,
) -> JString<'a> {
    let path: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
    let f = match File::open(&path) {
        Ok(f) => f,
        Err(e) => return env.new_string(format!("open error: {}", e)).unwrap(),
    };
    let info = match inspect_apk(BufReader::new(f)) {
        Ok(i) => i,
        Err(e) => return env.new_string(format!("inspect error: {}", e)).unwrap(),
    };
    let host = Arch::host();
    let report = classify(&info, host);
    let result = format!(
        "path={:?};runnable={};abis={:?};nativeLibs={};reasons={}",
        report.path,
        report.runnable(),
        report.abis,
        report.native_lib_count,
        report.reasons.join(" | ")
    );
    env.new_string(result).unwrap_or_else(|_| env.new_string("").unwrap())
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_needsTranslation<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    path: JString<'a>,
) -> jboolean {
    let path: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
    let f = match File::open(&path) {
        Ok(f) => f,
        Err(_) => return 0,
    };
    let info = match inspect_apk(BufReader::new(f)) {
        Ok(i) => i,
        Err(_) => return 0,
    };
    if info.needs_translation(Arch::host()) {
        1
    } else {
        0
    }
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_runElf<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    path: JString<'a>,
) -> JString<'a> {
    let path: String = env.get_string(&path).map(|s| s.into()).unwrap_or_default();
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return env.new_string(format!("read error: {}", e)).unwrap(),
    };
    match run_elf(&bytes, 10_000_000) {
        Ok(r) => {
            let mut s = String::from_utf8_lossy(&r.output).to_string();
            s.push_str(&format!(
                "\n[halted={}, exit={}, steps={}]",
                r.halted, r.exit_code, r.steps
            ));
            if let Some(e) = r.error {
                s.push_str(&format!("\nerror: {}", e));
            }
            env.new_string(s).unwrap_or_else(|_| env.new_string("").unwrap())
        }
        Err(e) => env
            .new_string(format!("run error: {}", e))
            .unwrap_or_else(|_| env.new_string("").unwrap()),
    }
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_qemuCommand<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    guest_image: JString<'a>,
    apk_path: JString<'a>,
    ram_mb: jni::sys::jint,
) -> JString<'a> {
    let gi: String = env.get_string(&guest_image).map(|s| s.into()).unwrap_or_default();
    let ap: String = env.get_string(&apk_path).map(|s| s.into()).unwrap_or_default();
    let apk = if ap.is_empty() { None } else { Some(ap.as_str()) };
    let cmd = qemu_command(&gi, apk, ram_mb as u32);
    env.new_string(cmd).unwrap_or_else(|_| env.new_string("").unwrap())
}

#[no_mangle]
pub extern "C" fn Java_com_octospoon_app_OctoNative_memoryLimitBytes<'a>(
    _env: JNIEnv<'a>,
    _class: JClass<'a>,
) -> i64 {
    MemoryBudget::for_4gb().limit_bytes as i64
}
