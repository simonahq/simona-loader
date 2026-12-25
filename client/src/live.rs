use crate::api::{AuthPayload, Session, Wake, client};
use loader_api::{ClientRoute, SSE_SYNC_LINE};
use std::{io::BufRead, sync::mpsc, time::Duration};

pub type Update = Result<Session, &'static str>;

pub fn connect(token: &str) -> Result<impl BufRead + use<>, &'static str> {
    client().subscribe(token).map_err(|_| "Could not subscribe")
}

pub fn listen(session: Session, wake: Wake) -> mpsc::Receiver<Update> {
    let (tx, rx) = mpsc::sync_channel(2);
    std::thread::spawn(move || {
        let mut current = session;
        for retry in 0..3 {
            if retry > 0 {
                std::thread::sleep(Duration::from_secs(retry))
            }
            if let Ok(stream) = connect(&current.token) {
                for line in stream.lines().map_while(Result::ok) {
                    if line != SSE_SYNC_LINE {
                        continue;
                    }
                    match current
                        .clone()
                        .request(ClientRoute::Catalog, AuthPayload::CatalogOnly)
                    {
                        Ok(next) => current = next,
                        Err(e) => {
                            let _ = tx.send(Err(e));
                            wake();
                            return;
                        }
                    }
                    if tx.send(Ok(current.clone())).is_err() {
                        return;
                    }
                    wake();
                }
            }
        }
        let _ = tx.send(Err("Connection closed. Please sign in again."));
        wake();
    });
    rx
}
