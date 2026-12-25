mod common;

use loader::{
    api::{AuthPayload, Session, client, execute_unit},
    live,
};
use loader_api::{AdminRoute, ClientRoute, SSE_SYNC_LINE};
use serde_json::{Value, json};
use std::io::BufRead;

#[test]
#[ignore = "run via ./smoke against an isolated server"]
fn local_flow() {
    let password = std::env::var("LOADER_TEST_PASSWORD").unwrap();
    let panel = common::admin_post(
        AdminRoute::Panel,
        "",
        json!({"nick": "owner", "password": password}),
    );
    let admin = panel["token"].as_str().unwrap();

    let inv = common::admin_post(
        AdminRoute::InviteCreate,
        admin,
        json!({"role": "cue", "note": "smoke", "max_uses": 1}),
    );
    let invite_code = inv["code"].as_str().unwrap().to_owned();

    let user_pass = format!("{password}-reader");
    let user = Session::default()
        .request(
            ClientRoute::Register,
            AuthPayload::Credentials {
                nick: "reader".into(),
                password: user_pass.clone(),
                invite: Some(invite_code),
                remember: true,
            },
        )
        .unwrap();
    let rt1 = user.rotated_remember.clone().unwrap();

    let mut stream = live::connect(&user.token)
        .unwrap()
        .lines()
        .map_while(|r| r.ok())
        .filter(|s| s == SSE_SYNC_LINE);
    assert!(stream.next().is_some());

    let events = common::admin_post(AdminRoute::Logs, admin, json!({}));
    assert_eq!(events["events"][0]["device"]["client"], "Loader");
    assert!(
        client()
            .call_op::<_, Value>(AdminRoute::Logs.as_str(), &user.token, &json!({}))
            .is_err()
    );

    let mut files = json!({
        "product.json": r#"{"id":"guide","title":"Getting started","role":"act"}"#,
        "intro.txt": "first",
        "run.sh": "#!/bin/sh\necho ok > ran.marker\n"
    });
    common::admin_post(AdminRoute::Publish, admin, json!({"files": files}));
    assert!(stream.next().is_some());

    let user = user
        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
        .unwrap();
    assert!(user.items.is_empty());

    common::admin_post(
        AdminRoute::Grant,
        admin,
        json!({"nick": "reader", "role": "act"}),
    );
    let user = user
        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
        .unwrap();
    assert!(!user.items["guide"].available);
    assert!(stream.next().is_some());

    let unit_win = json!({
        "id": "guide",
        "os": "windows",
        "kind": "exec",
        "entry": "intro.txt",
        "hash": common::admin_post(AdminRoute::Users, admin, json!({}))["products"][0]["hash"]
    });
    assert!(
        client()
            .call_op::<_, Value>(AdminRoute::Unit.as_str(), &user.token, &unit_win)
            .is_err()
    );
    common::admin_post(AdminRoute::Unit, admin, unit_win);
    assert!(stream.next().is_some());

    let user = user
        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
        .unwrap();
    assert!(!user.items["guide"].available);

    files["unit.linux.json"] = json!(r#"{"kind":"exec","entry":"run.sh","cleanup":"after_exit"}"#);
    common::admin_post(AdminRoute::Publish, admin, json!({"files": files}));
    assert!(stream.next().is_some());

    let user = user
        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
        .unwrap();
    assert!(user.items["guide"].available);

    execute_unit(&user.token, "guide").unwrap();
    let logs = common::admin_post(AdminRoute::Logs, admin, json!({}));
    assert_eq!(logs["events"][0]["action"], "run");
    assert!(!logs.to_string().contains(&password));

    common::admin_post(
        AdminRoute::Grant,
        admin,
        json!({"nick": "reader", "role": "cue"}),
    );
    let user = user
        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
        .unwrap();
    assert!(user.items.is_empty());

    common::admin_post(AdminRoute::Remove, admin, json!({"id": "guide"}));

    let auto = Session::default()
        .request(
            ClientRoute::RememberLogin,
            AuthPayload::Remember {
                remember_token: rt1.clone(),
            },
        )
        .unwrap();
    let rt2 = auto.rotated_remember.clone().unwrap();
    assert_ne!(rt1, rt2);
    assert_eq!(auto.nick, "reader");
    assert!(
        Session::default()
            .request(
                ClientRoute::RememberLogin,
                AuthPayload::Remember {
                    remember_token: rt1
                },
            )
            .is_err()
    );
    auto.request(
        ClientRoute::Logout,
        AuthPayload::Logout {
            remember_token: Some(rt2.clone()),
        },
    )
    .unwrap();
    assert!(
        Session::default()
            .request(
                ClientRoute::RememberLogin,
                AuthPayload::Remember {
                    remember_token: rt2
                },
            )
            .is_err()
    );

    Session::default()
        .request(
            ClientRoute::Login,
            AuthPayload::Credentials {
                nick: "reader".into(),
                password: user_pass,
                invite: None,
                remember: false,
            },
        )
        .unwrap();
}
