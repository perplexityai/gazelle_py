use super::*;
use import_extractor_proto::gazelle_py::import_extractor as pb;
use prost::Message;
use std::ptr;

#[test]
fn dispatch_roundtrip_via_ffi() {
    let req = pb::Request {
        id: 42,
        data: Some(pb::request::Data::PyQuery(pb::PyQueryRequest {
            files: vec![],
        })),
    }
    .encode_to_vec();

    let mut out_ptr: *mut u8 = ptr::null_mut();
    let mut out_len: usize = 0;
    unsafe {
        gazelle_py_ie_dispatch(req.as_ptr(), req.len(), &mut out_ptr, &mut out_len);
    }
    assert!(!out_ptr.is_null());
    assert!(out_len > 0);

    let resp_bytes = unsafe { slice::from_raw_parts(out_ptr, out_len) };
    let resp = pb::Response::decode(resp_bytes).expect("decode");
    assert_eq!(resp.id, 42);
    assert!(matches!(resp.data, Some(pb::response::Data::PyResult(_))));

    unsafe { gazelle_py_ie_free(out_ptr, out_len) };
}

#[test]
fn dispatch_empty_input_returns_error_response() {
    let mut out_ptr: *mut u8 = ptr::null_mut();
    let mut out_len: usize = 0;
    unsafe {
        gazelle_py_ie_dispatch(ptr::null(), 0, &mut out_ptr, &mut out_len);
    }
    assert!(!out_ptr.is_null());
    let resp_bytes = unsafe { slice::from_raw_parts(out_ptr, out_len) };
    let resp = pb::Response::decode(resp_bytes).expect("decode");
    assert!(matches!(resp.data, Some(pb::response::Data::Error(_))));
    unsafe { gazelle_py_ie_free(out_ptr, out_len) };
}

#[test]
fn gazelle_py_ie_free_handles_null_and_zero() {
    unsafe { gazelle_py_ie_free(ptr::null_mut(), 0) };
    unsafe { gazelle_py_ie_free(ptr::null_mut(), 100) };
}
