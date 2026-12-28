//! A browser without a window: loads a test page, reports what its script would, and sends its forms. Proves the checks.

use std::io::{Error, Read, Result, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// Where the test pages are.
#[derive(Clone, Copy, Debug)]
pub struct Site(SocketAddr);

const PATIENCE: Duration = Duration::from_secs(10);

impl Site {
    pub fn new(address: SocketAddr) -> Site {
        Site(address)
    }

    /// Opens a page as a person sees it.
    pub fn visit(self, path: &str) -> Result<()> {
        self.tell(path, "loaded", path)
    }

    /// What the script on this page reports.
    pub fn tell(self, page: &str, what: &str, value: &str) -> Result<()> {
        let run = self.run(page)?;
        accepted(&self.post(
            "/report",
            &[("run", &run), ("what", what), ("value", value)],
        )?)
    }

    /// Sends a form from the page above it.
    pub fn send(self, form: &str, fields: &[(&str, &str)]) -> Result<()> {
        let above = form.rfind('/').map_or(form, |end| &form[..end]);
        let run = self.run(above)?;
        accepted(&self.post(form, &[&[("run", run.as_str())], fields].concat())?)
    }

    /// The run that this page belongs to, as it stands in the page.
    pub fn run(self, page: &str) -> Result<String> {
        let page = self.get(page)?;
        let run = page.split("data-run=\"").nth(1);
        let run = run.and_then(|rest| rest.split('"').next());
        run.map(String::from)
            .ok_or_else(|| Error::other("this page does not know its run"))
    }

    pub fn get(self, path: &str) -> Result<String> {
        let answer = self.ask(&format!("GET {path} HTTP/1.1\r\nHost: {}\r\n\r\n", self.0))?;
        accepted(&answer)?;
        Ok(answer)
    }

    pub fn post(self, path: &str, fields: &[(&str, &str)]) -> Result<String> {
        let fields = fields.iter();
        let fields: Vec<_> = fields
            .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
            .collect();
        let body = fields.join("&");
        self.ask(&format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/x-www-form-urlencoded\r\n\
             Content-Length: {}\r\n\r\n{body}",
            self.0,
            body.len()
        ))
    }

    fn ask(self, request: &str) -> Result<String> {
        let mut connection = TcpStream::connect_timeout(&self.0, PATIENCE)?;
        connection.set_read_timeout(Some(PATIENCE))?;
        connection.write_all(request.as_bytes())?;
        let mut answer = String::new();
        connection.read_to_string(&mut answer)?;
        Ok(answer)
    }
}

fn accepted(answer: &str) -> Result<()> {
    let status = answer.split(' ').nth(1).unwrap_or_default();
    if status.starts_with(['2', '3']) {
        Ok(())
    } else {
        Err(Error::other(format!("the test page answered {status}")))
    }
}

/// As a browser writes the fields of a form.
fn encode(text: &str) -> String {
    let code = |byte: u8| match byte {
        b' ' => "+".to_string(),
        byte if byte.is_ascii_alphanumeric() => char::from(byte).to_string(),
        byte => format!("%{byte:02X}"),
    };
    text.replace('\n', "\r\n").bytes().map(code).collect()
}
