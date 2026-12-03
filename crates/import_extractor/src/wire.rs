use crate::py;
use import_extractor_proto::gazelle_py::import_extractor as pb;
use prost::Message;
use rayon::prelude::*;

pub fn encode_response(resp: pb::Response) -> Vec<u8> {
    resp.encode_to_vec()
}

/// Decode a request frame and produce the encoded response bytes.
///
/// Returns an error response (encoded) when the input bytes don't decode as a `Request`.
pub fn dispatch(frame: &[u8]) -> Vec<u8> {
    let req = match pb::Request::decode(frame) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("import_extractor: invalid request: {e}");
            return encode_response(pb::Response {
                id: 0,
                data: Some(pb::response::Data::Error(pb::ResponseError {
                    message: format!("invalid request: {e}"),
                })),
            });
        }
    };

    let id = req.id;
    let resp = match req.data {
        Some(pb::request::Data::PyQuery(py_req)) => handle_py(id, py_req),
        None => pb::Response {
            id,
            data: Some(pb::response::Data::Error(pb::ResponseError {
                message: "missing request data".to_string(),
            })),
        },
    };

    encode_response(resp)
}

pub fn handle_py(id: u32, req: pb::PyQueryRequest) -> pb::Response {
    let results: Vec<pb::PyFileOutput> = req
        .files
        .par_iter()
        .filter_map(
            |f| match py::extract_imports_from_file(&f.path, &f.rel_path) {
                Ok(output) => Some(pb::PyFileOutput {
                    file_name: output.file_name,
                    modules: output
                        .modules
                        .into_iter()
                        .map(|m| pb::PyModule {
                            name: m.name,
                            lineno: m.lineno,
                            filepath: m.filepath,
                            from: m.from,
                            type_checking_only: m.type_checking_only,
                        })
                        .collect(),
                    comments: output.comments,
                    has_main: output.has_main,
                    is_empty: output.is_empty,
                }),
                Err(e) => {
                    eprintln!("import_extractor: skipping {}: {e}", f.path);
                    None
                }
            },
        )
        .collect();

    pb::Response {
        id,
        data: Some(pb::response::Data::PyResult(pb::PyResponseResult {
            results,
        })),
    }
}

#[cfg(test)]
#[path = "wire.test.rs"]
mod tests;
