use super::*;
use crate::catalogs::encode;

fn prefix(data: &Value) -> Option<&'static str> {
    match data["provider"].as_str()? {
        "Plex" => Some("PLEX"),
        "Music Assistant" => Some("MUSIC_ASSISTANT"),
        _ => None,
    }
}

fn address(raw: &str, plex: bool) -> Option<String> {
    let raw = raw.trim().trim_end_matches('/');
    let (protocol, host) = raw.split_once("://").unwrap_or(("", raw));
    let (name, port) =
        if let Some((name, port)) = host.rsplit_once(':').filter(|_| !host.ends_with(']')) {
            if port.parse::<u16>().ok()? == 0 {
                return None;
            }
            (name, Some(port))
        } else {
            (host, None)
        };
    let local = if name.starts_with('[') && name.ends_with(']') {
        let ip = name[1..name.len() - 1].parse::<std::net::Ipv6Addr>().ok()?;
        ip.is_loopback() || ip.is_unique_local()
    } else if let Ok(ip) = name.parse::<std::net::Ipv4Addr>() {
        ip.is_private() || ip.is_loopback()
    } else {
        if name.is_empty()
            || name.contains([':', '[', ']'])
            || !name.bytes().any(|b| b.is_ascii_alphabetic())
        {
            return None;
        }
        !name.contains('.') || name.to_ascii_lowercase().ends_with(".local")
    };
    let base = match protocol {
        "" if local && port.is_none() => {
            format!("http://{name}:{}", if plex { 32400 } else { 8095 })
        }
        "" if local => format!("http://{host}"),
        "" => format!("https://{host}"),
        "https" => raw.to_owned(),
        "http" if local => raw.to_owned(),
        _ => return None,
    };
    Some(Server::new(&base, None)?.base)
}

// Same PIN and resources flow as radio-guaka. The account token is used
// only at plex.tv; a selected server receives its own resource token.
fn resources(rows: &Value) -> Option<Value> {
    let servers: Vec<_> = rows
        .as_array()?
        .iter()
        .filter_map(|row| {
            if !row["provides"]
                .as_str()?
                .split(',')
                .any(|s| s.trim() == "server")
            {
                return None;
            }
            let token = row["accessToken"].as_str()?;
            let mut endpoints: Vec<_> = row["connections"]
                .as_array()?
                .iter()
                .filter_map(|c| {
                    let uri = c["uri"].as_str()?;
                    if !uri.starts_with("https://") {
                        return None;
                    }
                    Some((c["relay"] == true, c["local"] != true, address(uri, true)?))
                })
                .collect();
            endpoints.sort();
            endpoints.dedup();
            if endpoints.is_empty() || token.is_empty() {
                return None;
            }
            Some(json!({"name":label(row["name"].as_str()?),"token":token,
            "urls":endpoints.into_iter().map(|(_,_,url)|url).collect::<Vec<_>>()}))
        })
        .collect();
    Some(json!({"servers":servers}))
}

fn plex_login(data: &Value, origin: &str) -> Option<Value> {
    let client = data["client"].as_str()?;
    if client.len() != 36 || !client.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        return None;
    }
    let id = format!("X-Plex-Client-Identifier: {client}");
    let mut args = vec![
        "-H",
        &id,
        "-H",
        "X-Plex-Product: aLLMedia",
        "-H",
        "X-Plex-Platform: macOS",
        "-H",
        concat!("X-Plex-Version: ", env!("CARGO_PKG_VERSION")),
    ];
    let mut plex = Server::new(origin, None)?;
    if let Some(pin) = data["pin"].as_u64() {
        let result = plex.send(&format!("/api/v2/pins/{pin}"), "", None, &args)?;
        if result["id"] != pin {
            return None;
        }
        let Some(token) = result["authToken"].as_str().filter(|s| !s.is_empty()) else {
            return Some(json!({"waiting":true}));
        };
        plex = Server::new(&plex.base, Some(token.to_string()))?;
        return resources(&plex.send(
            "/api/v2/resources?includeHttps=1&includeRelay=1",
            "X-Plex-Token: ",
            None,
            &args,
        )?);
    }
    args.extend(["--data", "strong=true"]);
    let response = plex.send("/api/v2/pins", "", None, &args)?;
    let code = encode(response["code"].as_str()?);
    Some(json!({"pin":response["id"].as_u64()?,
        "login":format!("https://app.plex.tv/auth#?clientID={client}&code={code}&context%5Bdevice%5D%5Bproduct%5D=aLLMedia")}))
}

impl Providers {
    pub fn settings(data: &Value) -> Option<Value> {
        let key = prefix(data)?;
        let base = format!("{key}_BASE_URL");
        let token = format!("{key}_TOKEN");
        if std::env::var_os(&base).is_some() {
            return Some(json!({"environment":true}));
        }
        let mut config = Self::configure(&Value::Null)?;
        if data["action"] == "providerSave" {
            if data["disconnect"] == true {
                config.as_object_mut()?.remove(&base);
                config.as_object_mut()?.remove(&token);
            } else {
                config[&base] = json!(address(data["url"].as_str()?, key == "PLEX")?);
                if data["token"].is_string() {
                    config[&token] = data["token"].clone();
                } else {
                    config.as_object_mut()?.remove(&token);
                }
            }
            Self::configure(&config)?;
        }
        Some(json!({"url":config[base].as_str().unwrap_or("")}))
    }

    pub fn connect(data: &Value) -> Option<Value> {
        let plex = prefix(data)? == "PLEX";
        if plex && data["client"].is_string() {
            return plex_login(data, "https://plex.tv");
        }
        let Some(url) = data["url"].as_str().and_then(|s| address(s, plex)) else {
            return Some(
                json!({"error":"Use a local hostname, LAN address or HTTPS server URL without a path."}),
            );
        };
        let mut token = data["token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from);
        if !plex && data["username"].is_string() {
            let login = Server::new(&url, None)?.request(
                "/auth/login",
                "",
                Some(json!({
                    "provider_id":"builtin","device_name":"aLLMedia",
                    "credentials":{"username":data["username"],"password":data["password"]}
                })),
            );
            let Some(value) = login.filter(|v| v["success"] == true && v["token"].is_string())
            else {
                return Some(
                    json!({"error":"Check the server address and Music Assistant login, or use an access token."}),
                );
            };
            token = Some(value["token"].as_str()?.into());
        }
        let server = Server::new(&url, token.clone())?;
        if plex {
            token.as_ref()?;
            if !plex::Plex(server).music_library()? {
                return Some(json!({"error":"No music library available. Check Plex sharing permissions."}));
            }
        } else {
            assistant::Assistant(server)
                .command("player_queues/all", json!({}))?
                .as_array()?;
        }
        Some(json!({"url":url,"token":token}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_polling_uses_account_token_only_for_resources() {
        let (server, calls) = super::super::tests::mock(vec![
            json!({"code":"a & b","id":9}),
            json!({"id":9}),
            json!({"id":8}),
            json!({"id":9,"authToken":"expired"}),
            Value::Null,
            json!({"id":9,"authToken":"account"}),
            json!([
                {"provides":"player"},
                {"provides":"server","accessToken":"unused","connections":[]},
                {"provides":"server","name":"Home","accessToken":"scoped",
                 "connections":[{"uri":"https://home.local"}]}
            ]),
        ]);
        let mut body = json!({"client":"12345678-1234-1234-1234-123456789abc"});
        let login = plex_login(&body, &server.base).unwrap();
        assert_eq!(login["pin"], 9);
        assert!(login["login"]
            .as_str()
            .unwrap()
            .contains("&code=a%20%26%20b&"));
        body["pin"] = json!(9);
        assert_eq!(
            plex_login(&body, &server.base),
            Some(json!({"waiting":true}))
        );
        assert!(plex_login(&body, &server.base).is_none());
        assert!(plex_login(&body, &server.base).is_none());
        let result = plex_login(&body, &server.base).unwrap();
        assert_eq!(
            result["servers"],
            json!([{"name":"Home","token":"scoped","urls":["https://home.local"]}])
        );
        let requests = calls.join().unwrap();
        assert!(requests[0].0.starts_with("POST /api/v2/pins "));
        assert!(requests[..4]
            .iter()
            .all(|(headers, _)| !headers.contains("X-Plex-Token")));
        assert!(requests[4].0.contains("X-Plex-Token: expired"));
        assert!(!requests[5].0.contains("X-Plex-Token"));
        assert!(requests[6].0.contains("X-Plex-Token: account"));
        // The account endpoint goes offline before the resource request.
        let (server, requests) = super::super::tests::mock(vec![json!({"id":9,"authToken":"account"})]);
        assert!(plex_login(&body, &server.base).is_none());
        assert_eq!(requests.join().unwrap().len(), 1);
        assert!(Providers::connect(&json!({"provider":"Plex","client":"invalid"})).is_none());
    }

    #[test]
    fn addresses_and_secure_plex_order() {
        assert_eq!(
            address("music.local:9000", false).unwrap(),
            "http://music.local:9000"
        );
        assert_eq!(
            address(" music.local ", false).unwrap(),
            "http://music.local:8095"
        );
        assert_eq!(
            address("192.168.1.2", true).unwrap(),
            "http://192.168.1.2:32400"
        );
        assert_eq!(
            address("music.example.org", false).unwrap(),
            "https://music.example.org"
        );
        for bad in [
            "host:0",
            "1234",
            "http://music.example.org",
            "https://user@host",
            "host/path",
            "host:99999",
            "http://192.168.2.3.invalid",
        ] {
            assert!(address(bad, false).is_none());
        }
        let list = resources(
            &json!([{"provides":"server","name":"Server","accessToken":"scoped",
            "connections":[{"uri":"https://relay.example","relay":true},{"uri":"http://host.local"},
            {"uri":"https://remote.example"},{"uri":"https://home.local","local":true}]}]),
        )
        .unwrap();
        assert_eq!(
            list["servers"][0]["urls"],
            json!([
                "https://home.local",
                "https://remote.example",
                "https://relay.example"
            ])
        );
    }
}
