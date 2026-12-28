//! Web tools for every provider: pages, web search (Brave, with the
//! operator's key) and lyrics (LRCLIB, no key).
use super::{
    Tool, clip,
    http::{Request, Transport, escape},
    provider::{error_text, host, is_local},
};
use serde_json::{Value, json};

const MAX_PAGE: u64 = 4 << 20;
const LYRICS: &str = "https://lrclib.net/api";
const SEARCH: &str = "https://api.search.brave.com/res/v1/web/search";

pub fn tools(search: bool) -> Vec<Tool> {
    let mut tools = vec![
        Tool {
            name: "search_lyrics",
            description: "Searches an online lyrics database by song title, artist or a line. \
                Returns ids to use with get_lyrics or import_lyrics. Try other spellings, the \
                original language title, or the web, when it finds nothing."
                .into(),
            schema: json!({ "type": "object", "properties": {
                "query": { "type": "string" } }, "required": ["query"] }),
        },
        Tool {
            name: "get_lyrics",
            description: "The full text of one search_lyrics result.".into(),
            schema: json!({ "type": "object", "properties": {
                "lyrics_id": { "type": "integer" } }, "required": ["lyrics_id"] }),
        },
        Tool {
            name: "fetch_url",
            description: "Reads a web page or text file and returns its text.".into(),
            schema: json!({ "type": "object", "properties": {
                "url": { "type": "string" } }, "required": ["url"] }),
        },
    ];
    if search {
        tools.push(Tool {
            name: "web_search",
            description: "Searches the web. Returns titles, addresses and snippets; read a \
                result with fetch_url."
                .into(),
            schema: json!({ "type": "object", "properties": {
                "query": { "type": "string" } }, "required": ["query"] }),
        });
    }
    tools
}

fn get(
    transport: &dyn Transport,
    url: String,
    headers: Vec<(&'static str, String)>,
    redirects: u32,
) -> Result<(String, String), String> {
    let response = transport.send(Request {
        url,
        headers,
        body: None,
        redirects,
    })?;
    let (status, kind) = (response.status, response.content_type.clone());
    let body = response.text(MAX_PAGE)?;
    if (200..300).contains(&status) {
        Ok((kind, body))
    } else {
        Err(error_text(status, &body))
    }
}

fn parse(body: &str) -> Result<Value, String> {
    serde_json::from_str(body).map_err(|_| "the service sent an unreadable answer".into())
}

/// A lyrics entry: title, artist and plain text.
pub struct Lyrics {
    pub title: String,
    pub artist: String,
    pub text: String,
}

fn lyrics_of(entry: &Value) -> Lyrics {
    let field = |name: &str| entry[name].as_str().unwrap_or("").trim().to_owned();
    Lyrics {
        title: field("trackName"),
        artist: field("artistName"),
        text: field("plainLyrics").replace("\r\n", "\n"),
    }
}

pub fn search_lyrics(transport: &dyn Transport, query: &str) -> Result<String, String> {
    let url = format!("{LYRICS}/search?q={}", escape(query));
    let list = parse(&get(transport, url, Vec::new(), 3)?.1)?;
    let found: Vec<Value> = list
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["plainLyrics"].as_str().is_some_and(|t| !t.is_empty()))
        .take(15)
        .map(|entry| {
            let lyrics = lyrics_of(entry);
            let lines = lyrics.text.lines().filter(|l| !l.trim().is_empty());
            json!({ "lyrics_id": entry["id"], "title": lyrics.title, "artist": lyrics.artist,
                    "album": entry["albumName"], "lines": lines.clone().count(),
                    "first_line": lines.clone().next() })
        })
        .collect();
    if found.is_empty() {
        return Ok("No lyrics found.".into());
    }
    Ok(Value::from(found).to_string())
}

pub fn get_lyrics(transport: &dyn Transport, id: u64) -> Result<Lyrics, String> {
    let entry = parse(&get(transport, format!("{LYRICS}/get/{id}"), Vec::new(), 3)?.1)?;
    let lyrics = lyrics_of(&entry);
    if lyrics.text.is_empty() {
        return Err("that entry has no lyrics".into());
    }
    Ok(lyrics)
}

pub fn web_search(transport: &dyn Transport, key: &str, query: &str) -> Result<String, String> {
    let headers = vec![
        ("x-subscription-token", key.to_owned()),
        ("accept", "application/json".into()),
    ];
    let url = format!("{SEARCH}?count=10&q={}", escape(query));
    let answer = parse(&get(transport, url, headers, 0)?.1)?;
    let found: Vec<Value> = answer["web"]["results"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let snippet = page_text(r["description"].as_str().unwrap_or(""));
            json!({ "title": r["title"], "url": r["url"], "snippet": snippet })
        })
        .collect();
    if found.is_empty() {
        return Ok("Nothing found.".into());
    }
    Ok(Value::from(found).to_string())
}

pub fn fetch_url(transport: &dyn Transport, url: &str) -> Result<String, String> {
    let name = host(url);
    if name.is_empty() {
        return Err("only http and https addresses can be read".into());
    }
    // A page must not send the assistant to a router or a local service.
    if is_local(name) {
        return Err("addresses on this computer or network are not read".into());
    }
    let (kind, body) = get(transport, url.to_owned(), Vec::new(), 5)?;
    let text = if kind.contains("html") || (kind.is_empty() && body.contains('<')) {
        page_text(&body)
    } else if kind.is_empty() || kind.contains("text") || kind.contains("json") {
        body
    } else {
        return Err(format!("that address holds {kind}, not text"));
    };
    Ok(clip(text, super::MAX_OUTPUT))
}

/// The readable text of an HTML page: no scripts, styles or tags, one line
/// per block, common entities decoded.
pub fn page_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        out.push_str(&decode(&rest[..open]).replace(['\n', '\r', '\t'], " "));
        rest = &rest[open..];
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.split_once("-->").map_or("", |(_, after)| after);
            continue;
        }
        let Some(close) = rest.find('>') else {
            return tidy(&out);
        };
        let tag = rest[1..close].to_ascii_lowercase();
        rest = &rest[close + 1..];
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        match name.as_str() {
            "script" | "style" | "noscript" | "svg" | "template" if !tag.starts_with('/') => {
                let end = format!("</{name}");
                let at = rest
                    .char_indices()
                    .map(|(i, _)| i)
                    .find(|&i| {
                        rest.get(i..i + end.len())
                            .is_some_and(|t| t.eq_ignore_ascii_case(&end))
                    })
                    .unwrap_or(rest.len());
                rest = &rest[at..];
            }
            "p" | "div" | "section" | "article" | "table" | "ul" | "ol" | "pre" | "blockquote"
            | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => out.push_str("\n\n"),
            "br" | "li" | "tr" | "title" | "option" => out.push('\n'),
            "td" | "th" => out.push(' '),
            _ => {}
        }
    }
    out.push_str(&decode(rest));
    tidy(&out)
}

fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        out.push_str(&line);
    }
    out
}

fn decode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let decoded = end.and_then(|end| {
            let name = &rest[1..end];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" | "rsquo" | "lsquo" => '\'',
                "nbsp" => ' ',
                "ndash" => '–',
                "mdash" => '—',
                "hellip" => '…',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let code = match number.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => number.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_become_plain_lines() {
        let html = "<html><head><title>Song &amp; more</title><style>p{}</style>\
            <script>if (a < b) { x('</p>') }</script></head><body><!-- <p>no</p> -->\
            <h1>Verse</h1><p>Line one<br/>Line&#32;two &#x2014; é</p>\n<p>  Next  </p> a &b";
        assert_eq!(
            page_text(html),
            "Song & more\n\nVerse\n\nLine one\nLine two — é\n\nNext\n\na &b"
        );
        assert_eq!(page_text("<p unclosed"), "");
        assert_eq!(page_text("<script>é"), "");
    }

    #[test]
    fn local_addresses_are_not_read() {
        struct Never;
        impl Transport for Never {
            fn send(&self, _: Request) -> Result<super::super::http::Response, String> {
                panic!("no request may be made")
            }
        }
        for url in [
            "http://127.0.0.1/x",
            "http://localhost:11434",
            "https://192.168.0.1",
            "http://[::1]/",
            "file:///c:/windows",
        ] {
            assert!(fetch_url(&Never, url).is_err(), "{url}");
        }
    }

    /// Talks to the real services: `cargo test --lib live_services -- --ignored`.
    #[test]
    #[ignore = "needs the internet"]
    fn live_services_answer_over_tls() {
        use super::super::{http::Network, provider::Settings};
        let network = Network::new();
        let found = search_lyrics(&network, "amazing grace").unwrap();
        assert!(found.contains("lyrics_id"), "{found}");
        let page = fetch_url(&network, "https://example.com/").unwrap();
        assert!(page.contains("Example Domain"), "{page}");
        for provider in ["anthropic", "openai"] {
            let settings = Settings {
                provider: provider.into(),
                ..Default::default()
            };
            let refused = settings.endpoint(Some("not-a-key".into())).models(&network);
            assert!(refused.unwrap_err().starts_with("401: "));
        }
    }
}
