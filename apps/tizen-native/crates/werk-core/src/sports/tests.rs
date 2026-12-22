//! A server with no sports routes: ESPN is asked and the channels matched here.

use serde_json::{Value, json};
use wiremock::matchers::{method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::CoreError;
use crate::jellyfin::client::{Client, Device};

fn client(server: &MockServer, espn: &MockServer) -> Client {
    let device = Device {
        name: "tv".into(),
        id: "d".into(),
        version: "1".into(),
    };
    let http = crate::build_http_client("test").expect("client");
    Client::new(http, server.uri(), device)
        .signed_in("t", "u")
        .with_sports_source(espn.uri())
}

fn team(id: &str, name: &str) -> Value {
    json!({ "id": id, "displayName": name, "shortDisplayName": name,
        "abbreviation": "ABC", "color": "ff0000", "logo": "https://a/c.png" })
}

fn event() -> Value {
    let side = |at: &str, id: &str, name: &str, score: &str, won: bool| {
        json!({ "homeAway": at, "team": team(id, name), "score": score,
            "winner": won, "form": "wwdlwl" })
    };
    json!({ "id": "7", "date": "2026-12-22T15:00:00Z", "name": "Arsenal v Chelsea",
        "competitions": [{
            "date": "2026-12-22T15:00:00Z",
            "status": { "type": { "state": "post", "shortDetail": "FT" } },
            "venue": { "fullName": "Emirates", "address": { "city": "London" } },
            "broadcasts": [{ "names": ["Sky Sports"] }],
            "details": [{ "scoringPlay": true, "team": { "id": "1" }, "penaltyKick": true,
                "athletesInvolved": [{ "shortName": "Saka" }], "clock": { "displayValue": "9'" } }],
            "competitors": [side("home", "1", "Arsenal", "1", true),
                side("away", "2", "Chelsea", "0", false)],
        }] })
}

async fn answering(server: &MockServer, verb: &str, at: &str, body: Value) {
    Mock::given(method(verb))
        .and(path(at))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn servers() -> (MockServer, MockServer) {
    let (server, espn) = (MockServer::start().await, MockServer::start().await);
    let soccer = "/apis/site/v2/sports/soccer/eng.1";
    answering(
        &espn,
        "GET",
        &format!("{soccer}/scoreboard"),
        json!({ "events": [event()] }),
    )
    .await;
    let summary = json!({
        "header": { "competitions": [event()["competitions"][0].clone()] },
        "keyEvents": [
            { "type": { "type": "yellow-card" }, "team": { "id": "2" },
              "participants": [{ "athlete": { "displayName": "Palmer" } }] },
            { "type": { "text": "Goal" }, "team": { "id": "1" }, "scoringPlay": true },
            { "type": { "text": "Throw in" } },
        ],
        "boxscore": { "teams": [
            { "team": { "id": "1" }, "statistics": [{ "name": "shots", "displayValue": "9" }] },
            { "team": { "id": "2" }, "statistics": [{ "name": "shots", "displayValue": "3" }] },
        ] },
        "rosters": [{ "homeAway": "home", "formation": "4-3-3",
            "roster": [{ "athlete": { "id": "9", "shortName": "Saka" }, "starter": true }] }],
        "gameInfo": { "attendance": 60000 },
    });
    answering(&espn, "GET", &format!("{soccer}/summary"), summary).await;
    let entry = |id: &str, name: &str, rank: u32| {
        json!({ "team": team(id, name), "note": { "color": "#000", "description": "Up" },
            "stats": [{ "name": "rank", "value": rank }, { "name": "points", "value": 30 }] })
    };
    let table = json!({ "children": [{ "name": "League", "standings": { "entries": [
        entry("2", "Chelsea", 2), entry("1", "Arsenal", 1)] } }] });
    answering(
        &espn,
        "GET",
        "/apis/v2/sports/soccer/eng.1/standings",
        table,
    )
    .await;
    Mock::given(path_regex("/teams/1/schedule$"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "events": [event()] })))
        .mount(&espn)
        .await;
    (server, espn)
}

#[tokio::test]
async fn a_server_without_sports_routes_has_them_read_from_espn() {
    let (server, espn) = servers().await;
    let client = client(&server, &espn);
    let get = async |path: &str, query: &[(&str, String)]| {
        client.get::<Value>(path, query).await.expect(path)
    };

    let catalog = get("/Werk/Sports/Catalog", &[]).await;
    assert_eq!(catalog["competitions"].as_array().map(Vec::len), Some(30));
    assert_eq!(catalog["defaults"][0], "soccer/eng.1");

    let query = [
        ("date", "2026-12-22".to_owned()),
        ("leagues", "soccer/eng.1,nope".to_owned()),
    ];
    let hub: super::Hub = client.get("/Werk/Sports/Hub", &query).await.expect("hub");
    assert!(hub.partial);
    let match_ = &hub.groups[0].fixtures[0];
    assert_eq!(match_.title, "Arsenal v Chelsea");
    assert_eq!(match_.home_score.as_deref(), Some("1"));
    assert_eq!(match_.goals[0].note.as_deref(), Some("penalty"));
    assert_eq!(match_.home.as_ref().map(|t| t.form.len()), Some(5));

    let base = "/Werk/Sports/Competitions/soccer/eng.1";
    let month = [("month", "2026-12".to_owned())];
    assert_eq!(get(&format!("{base}/Matches"), &month).await[0]["id"], "7");
    let table = get(&format!("{base}/Standings"), &[]).await;
    assert_eq!(table[0]["rows"][0]["team"]["name"], "Arsenal");
    assert_eq!(
        get(&format!("{base}/Teams"), &[]).await[0]["name"],
        "Arsenal"
    );

    let club: Value = client
        .get("/Werk/Sports/Teams/soccer/eng.1/1", &[])
        .await
        .expect("team");
    assert_eq!(club["results"].as_array().map(Vec::len), Some(1));
    assert_eq!(club["standings"].as_array().map(Vec::len), Some(2));

    let detail: super::MatchDetail = client
        .get("/Werk/Sports/Matches/soccer/eng.1/7", &[])
        .await
        .expect("match");
    assert_eq!(detail.events.len(), 2);
    assert_eq!(detail.stats[0].key, "shots");
    assert_eq!(detail.lineups[0].players[0].name, "Saka");
    assert_eq!(detail.attendance, Some(60000));
}

#[tokio::test]
async fn the_users_channels_showing_a_match_are_found_here() {
    let (server, espn) = servers().await;
    let channel = |id: &str, name: &str| json!({ "Id": id, "Name": name });
    let channels = json!({ "TotalRecordCount": 4, "Items": [
        channel("a", "UK: Sky Sports Main Event FHD"),
        channel("b", "Cooking"),
        channel("c", "BR | ESPN ᴴᴰ"),
        channel("d", "Arsenal x Chelsea 4K"),
    ] });
    Mock::given(path("/LiveTv/Channels"))
        .and(query_param("addCurrentProgram", "false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(channels))
        .mount(&server)
        .await;
    let guide = json!({ "Items": [{ "ChannelId": "c", "Name": "Arsenal vs Chelsea",
        "StartDate": "2026-12-22T15:00:00Z", "EndDate": "2026-12-22T17:00:00Z" }] });
    answering(&server, "POST", "/LiveTv/Programs", guide).await;
    let found = json!({ "Items": [channel("e", "Chelsea v Arsenal replay")] });
    answering(&server, "GET", "/Items", found).await;
    let views = json!({ "Items": [{ "CollectionType": "livetv" }] });
    answering(&server, "GET", "/UserViews", views).await;

    let query = [
        ("lang", "en".to_owned()),
        ("region", "uk".to_owned()),
        ("minQuality", "HD".to_owned()),
    ];
    let streams: Value = client(&server, &espn)
        .get("/Werk/Sports/Matches/soccer/eng.1/7/Streams", &query)
        .await
        .expect("streams");
    let ids: Vec<&str> = streams
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s["channelId"].as_str())
        .collect();
    assert_eq!(ids, ["c", "d", "a", "e"]);
    assert_eq!(streams[0]["source"], "guide");
    assert_eq!(streams[0]["channelName"], "ESPN");
    assert_eq!(streams[2]["source"], "broadcaster");
}

#[tokio::test]
async fn every_channel_is_read_past_the_servers_page() {
    let (server, espn) = servers().await;
    for (start, id) in [("0", "a"), ("1", "b")] {
        let page = json!({ "TotalRecordCount": 2, "Items": [{ "Id": id }] });
        Mock::given(path("/LiveTv/Channels"))
            .and(query_param("startIndex", start))
            .respond_with(ResponseTemplate::new(200).set_body_json(page))
            .mount(&server)
            .await;
    }
    let answer: Value = client(&server, &espn)
        .get("/LiveTv/Channels", &[])
        .await
        .expect("channels");
    assert_eq!(answer["Items"].as_array().map(Vec::len), Some(2));
}

#[tokio::test]
async fn a_server_whose_catalogue_fails_has_sports_read_from_espn() {
    let (server, espn) = servers().await;
    Mock::given(path("/Werk/Sports/Catalog"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let answer = client(&server, &espn)
        .get::<Value>("/Werk/Sports/Catalog", &[])
        .await;
    assert!(answer.expect("catalogue")["competitions"].is_array());
}

#[tokio::test]
async fn races_fight_cards_and_tennis_are_read_from_their_boards() {
    let (server, espn) = (MockServer::start().await, MockServer::start().await);
    let bout = |id: &str| {
        json!({ "id": id, "type": { "abbreviation": "LW" },
            "status": { "type": { "state": "in" } },
            "competitors": [
                { "order": 2, "athlete": { "displayName": "Bee" } },
                { "order": 1, "winner": true,
                  "athlete": { "displayName": "Ay", "flag": { "href": "https://a/f.png" } } }] })
    };
    let board = json!({ "events": [
        { "id": "9", "date": "2026-12-22T01:00:00Z", "name": "Card",
          "status": { "type": { "name": "STATUS_POSTPONED" } },
          "circuit": { "fullName": "Track" },
          "competitions": [bout("1"), bout("2")] },
        { "name": "no id" },
    ] });
    for sport in ["racing/f1", "mma/ufc", "tennis/atp"] {
        let at = format!("/apis/site/v2/sports/{sport}/scoreboard");
        answering(&espn, "GET", &at, board.clone()).await;
    }
    let client = client(&server, &espn);
    for (key, event, state) in [
        ("racing/f1", "9-2", "live"),
        ("mma/ufc", "9", "postponed"),
        ("tennis/atp", "9", "postponed"),
    ] {
        let found: super::MatchDetail = client
            .get(
                &format!("/Werk/Sports/Matches/{key}/{event}"),
                &[("date", "2026-12-22".to_owned())],
            )
            .await
            .expect(key);
        assert_eq!(found.fixture.event_id, "9");
        assert_eq!(found.bouts[0].fighters[0].name, "Ay");
        let status = serde_json::to_value(found.fixture.status).expect("status");
        assert_eq!(status, state);
    }
    let missing = client
        .get::<Value>("/Werk/Sports/Matches/racing/f1/404", &[])
        .await;
    assert!(matches!(missing, Err(CoreError::NotFound(_))));
    let unknown = client
        .get::<Value>("/Werk/Sports/Competitions/golf/pga/Matches", &[])
        .await;
    assert!(unknown.is_err());
}

#[tokio::test]
async fn clubs_come_from_espns_list_when_nothing_else_names_them() {
    let (server, espn) = (MockServer::start().await, MockServer::start().await);
    let soccer = "/apis/site/v2/sports/soccer/eng.fa";
    let board = json!({ "events": [] });
    answering(&espn, "GET", &format!("{soccer}/scoreboard"), board).await;
    let list = json!({ "sports": [{ "leagues": [{ "teams": [
        { "team": team("3", "Leeds") }, { "team": {} }] }] }] });
    answering(&espn, "GET", &format!("{soccer}/teams"), list).await;
    let client = client(&server, &espn);
    let clubs: Value = client
        .get("/Werk/Sports/Competitions/soccer/eng.fa/Teams", &[])
        .await
        .expect("teams");
    assert_eq!(clubs.as_array().map(Vec::len), Some(1));
    assert_eq!(clubs[0]["name"], "Leeds");
    // ESPN failing leaves the hub standing, marked partial.
    let hub: super::Hub = client
        .get(
            "/Werk/Sports/Hub",
            &[("leagues", "soccer/por.1".to_owned())],
        )
        .await
        .expect("hub");
    assert!(hub.partial && hub.groups.is_empty());
}

#[tokio::test]
async fn the_session_token_stays_with_its_own_server() {
    let (server, other) = (MockServer::start().await, MockServer::start().await);
    for host in [&server, &other] {
        answering(host, "GET", "/a.png", json!({})).await;
    }
    let client = client(&server, &other);
    for host in [&server, &other] {
        client
            .bytes(&format!("{}/a.png", host.uri()))
            .await
            .expect("bytes");
    }
    let signed = async |host: &MockServer| {
        let asked = host.received_requests().await.expect("requests");
        asked[0].headers.contains_key("authorization")
    };
    assert!(signed(&server).await);
    assert!(!signed(&other).await);
}
