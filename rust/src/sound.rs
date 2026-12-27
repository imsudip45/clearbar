//! The devices sound can come out of, the microphone, and the volume of each program.

use windows::{core::*, Win32::{Foundation::*, Devices::FunctionDiscovery::PKEY_Device_FriendlyName, Media::{Audio::{Endpoints::*, *}, KernelStreaming::*}, System::Com::{StructuredStorage::*, *}}};

#[derive(Clone, PartialEq, Debug)] pub struct Output { pub id: String, pub name: String, pub used: bool }
fn all() -> Result<IMMDeviceEnumerator> { unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) } }
fn text(p: PWSTR) -> String { unsafe { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s } }
fn name(d: &IMMDevice) -> String { unsafe { d.OpenPropertyStore(STGM_READ).and_then(|s| s.GetValue(&PKEY_Device_FriendlyName)).ok().and_then(|v| PropVariantToStringAlloc(&v).ok()).map(text).unwrap_or_default() } }

pub fn outputs() -> Vec<Output> { unsafe {
    let list = || -> Result<Vec<Output>> { let e = all()?; let used = e.GetDefaultAudioEndpoint(eRender, eMultimedia).and_then(|d| d.GetId()).map(text).unwrap_or_default(); let c = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?; (0..c.GetCount()?).map(|i| { let d = c.Item(i)?; let id = text(d.GetId()?); Ok(Output { name: name(&d), used: id == used, id }) }).collect() }; list().unwrap_or_default()
} }

/// Windows has no documented way to choose the output. This is the one its own Sound settings use, unchanged since Windows 7.
pub fn choose(id: &str) { unsafe {
    const POLICY: GUID = GUID::from_u128(0x870AF99C_171D_4F9E_AF0D_E63DF40C2BC9); const HOW: GUID = GUID::from_u128(0xF8679F50_850A_41CF_9C72_430F290290C8); const SET_DEFAULT: usize = 13;
    let Ok(o) = CoCreateInstance::<_, IUnknown>(&POLICY, None, CLSCTX_ALL) else { return }; let mut p = std::ptr::null_mut(); if o.query(&HOW, &mut p).is_err() || p.is_null() { return; } let p = IUnknown::from_raw(p); let table = *(p.as_raw() as *const *const usize);
    let set: unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*table.add(SET_DEFAULT)); let id = HSTRING::from(id); for role in 0..3 { let _ = set(p.as_raw(), PCWSTR(id.as_ptr()), role); }
} }

/// Connects or disconnects a Bluetooth headset or speaker, known by its name. False when it is no sound device.
pub fn bluetooth(called: &str, connect: bool) -> bool { unsafe {
    let called = called.to_lowercase(); let mut any = false; let Ok(e) = all() else { return false }; let Ok(c) = e.EnumAudioEndpoints(eAll, DEVICE_STATE(DEVICE_STATE_ACTIVE.0 | DEVICE_STATE_UNPLUGGED.0)) else { return false };
    for i in 0..c.GetCount().unwrap_or(0) {
        let one = || -> Result<()> {
            let d = c.Item(i)?; if !name(&d).to_lowercase().contains(&called) { return Err(E_FAIL.into()); } let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None)?; let filter = t.GetConnector(0)?.GetDeviceIdConnectedTo()?; let f = e.GetDevice(PCWSTR(filter.0)); CoTaskMemFree(Some(filter.0 as _)); let ks: IKsControl = f?.Activate(CLSCTX_ALL, None)?;
            let p = KSIDENTIFIER { Anonymous: KSIDENTIFIER_0 { Anonymous: KSIDENTIFIER_0_0 { Set: GUID::from_u128(0x7FA06C40_B8F6_4C7E_8556_E8C33A12E54D), Id: u32::from(!connect), Flags: 1 } } }; let mut n = 0; ks.KsProperty(&p, size_of::<KSIDENTIFIER>() as u32, std::ptr::null_mut(), 0, &mut n)
        }; any |= one().is_ok();
    } any
} }

fn mic() -> Option<IAudioEndpointVolume> { unsafe { all().ok()?.GetDefaultAudioEndpoint(eCapture, eMultimedia).ok()?.Activate(CLSCTX_ALL, None).ok() } }
/// Whether the microphone is muted. Nothing without one.
pub fn mic_muted() -> Option<bool> { unsafe { mic()?.GetMute().ok().map(|m| m.as_bool()) } }
pub fn mute_mic(on: bool) { if let Some(m) = mic() { unsafe { let _ = m.SetMute(on, std::ptr::null()); } } }

/// A program that has sound open right now. It can have more than one.
pub struct Program { pub target: String, pub name: String, pub percent: i32, volumes: Vec<ISimpleAudioVolume> }
impl Program { pub fn set(&mut self, percent: i32) { self.percent = percent.clamp(0, 100); for v in &self.volumes { unsafe { let _ = v.SetMasterVolume(self.percent as f32 / 100.0, std::ptr::null()); } } } }
pub fn programs() -> Vec<Program> { unsafe {
    let mut out: Vec<Program> = Vec::new();
    let mut read = || -> Result<()> {
        let m: IAudioSessionManager2 = all()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?; let list = m.GetSessionEnumerator()?;
        for i in 0..list.GetCount()? {
            let Ok(s) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue }; if s.GetState()? == AudioSessionStateExpired || s.IsSystemSoundsSession() == S_OK { continue; } let (Ok(pid), Ok(v)) = (s.GetProcessId(), s.cast::<ISimpleAudioVolume>()) else { continue };
            let Some(target) = crate::apps::program(pid) else { continue }; match out.iter_mut().find(|p| p.target.eq_ignore_ascii_case(&target)) { Some(p) => p.volumes.push(v), None => out.push(Program { name: crate::worker::name(&target), percent: (v.GetMasterVolume()? * 100.0).round() as i32, target, volumes: vec![v] }) }
        } Ok(())
    }; let _ = read(); out
} }
