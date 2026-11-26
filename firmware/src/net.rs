//! WiFi: join the saved network (station), otherwise run the setup access point.
use anyhow::Result;
use esp_idf_svc::eventloop::EspSystemEventLoop;
use esp_idf_svc::hal::modem::Modem;
use esp_idf_svc::nvs::{EspDefaultNvsPartition, EspNvs, NvsDefault};
use esp_idf_svc::wifi::{AccessPointConfiguration, AuthMethod, BlockingWifi, ClientConfiguration, Configuration, EspWifi, WifiDeviceId};
use sigcore::wifi::WifiInfo;

pub const AP_PASSWORD: &str = "rigolcheck";
pub const HOSTNAME: &str = "rigol-check";
const NVS_NS: &str = "wifi";

pub fn load_credentials(nvs: &EspNvs<NvsDefault>) -> Option<(String, String)> {
    let (mut a, mut b) = ([0u8; 33], [0u8; 65]);
    let ssid = nvs.get_str("ssid", &mut a).ok()??.to_string();
    let pass = nvs.get_str("pass", &mut b).ok().flatten().unwrap_or("").to_string();
    Some((ssid, pass))
}

pub fn save_credentials(nvs: &EspNvs<NvsDefault>, ssid: &str, pass: &str) -> Result<()> {
    nvs.set_str("ssid", ssid)?;
    nvs.set_str("pass", pass)?;
    Ok(())
}

pub fn erase_credentials(nvs: &EspNvs<NvsDefault>) -> Result<()> {
    nvs.remove("ssid")?;
    nvs.remove("pass")?;
    Ok(())
}

pub fn open_nvs(part: EspDefaultNvsPartition) -> Result<EspNvs<NvsDefault>> {
    Ok(EspNvs::new(part, NVS_NS, true)?)
}

pub fn start(
    modem: Modem<'static>,
    sysloop: EspSystemEventLoop,
    part: EspDefaultNvsPartition,
    creds: Option<(String, String)>,
) -> Result<(BlockingWifi<EspWifi<'static>>, WifiInfo)> {
    let mut wifi = BlockingWifi::wrap(EspWifi::new(modem, sysloop.clone(), Some(part))?, sysloop)?;
    if let Some((ssid, pass)) = creds {
        match join(&mut wifi, &ssid, &pass) {
            Ok(ip) => return Ok((wifi, WifiInfo { mode: "sta", ssid, ip })),
            Err(e) => log::warn!("could not join '{ssid}': {e:?}; falling back to setup AP"),
        }
        let _ = wifi.stop();
    }
    let info = access_point(&mut wifi)?;
    Ok((wifi, info))
}

fn join(wifi: &mut BlockingWifi<EspWifi<'static>>, ssid: &str, pass: &str) -> Result<String> {
    wifi.set_configuration(&Configuration::Client(ClientConfiguration {
        ssid: ssid.try_into().map_err(|_| anyhow::anyhow!("ssid too long"))?,
        password: pass.try_into().map_err(|_| anyhow::anyhow!("password too long"))?,
        auth_method: if pass.is_empty() { AuthMethod::None } else { AuthMethod::WPA2Personal },
        ..Default::default()
    }))?;
    wifi.start()?;
    let mut last = None;
    for attempt in 1..=3 {
        log::info!("joining '{ssid}' (attempt {attempt})");
        match wifi.connect().and_then(|_| wifi.wait_netif_up()) {
            Ok(()) => {
                let ip = wifi.wifi().sta_netif().get_ip_info()?.ip.to_string();
                log::info!("joined '{ssid}', IP {ip}");
                return Ok(ip);
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap().into())
}

fn access_point(wifi: &mut BlockingWifi<EspWifi<'static>>) -> Result<WifiInfo> {
    let mac = wifi.wifi().get_mac(WifiDeviceId::Ap)?;
    let ssid = format!("{HOSTNAME}-{:02X}{:02X}", mac[4], mac[5]);
    wifi.set_configuration(&Configuration::AccessPoint(AccessPointConfiguration {
        ssid: ssid.as_str().try_into().unwrap(),
        password: AP_PASSWORD.try_into().unwrap(),
        auth_method: AuthMethod::WPA2Personal,
        channel: 1,
        ..Default::default()
    }))?;
    wifi.start()?;
    wifi.wait_netif_up()?;
    let ip = wifi.wifi().ap_netif().get_ip_info()?.ip.to_string();
    log::info!("setup AP '{ssid}' (password '{AP_PASSWORD}') at http://{ip}/");
    Ok(WifiInfo { mode: "ap", ssid, ip })
}
