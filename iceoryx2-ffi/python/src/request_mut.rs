// Copyright (c) 2025 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache Software License 2.0 which is available at
// https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
// which is available at https://opensource.org/licenses/MIT.
//
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::payload_access;
use crate::python_types::{PayloadKind, ensure};
use iceoryx2::service::marker::{CustomHeaderMarker, CustomPayloadMarker};
use iceoryx2_log::fatal_panic;
use pyo3::prelude::*;

use crate::{
    error::RequestSendError,
    parc::Parc,
    pending_response::{PendingResponse, PendingResponseType},
    request_header::RequestHeader,
    type_storage::TypeStorage,
};

type IpcRequestMut = iceoryx2::request_mut::RequestMut<
    crate::IpcService,
    [CustomPayloadMarker],
    CustomHeaderMarker,
    [CustomPayloadMarker],
    CustomHeaderMarker,
>;
type LocalRequestMut = iceoryx2::request_mut::RequestMut<
    crate::LocalService,
    [CustomPayloadMarker],
    CustomHeaderMarker,
    [CustomPayloadMarker],
    CustomHeaderMarker,
>;

pub(crate) enum RequestMutType {
    Ipc(Option<IpcRequestMut>),
    Local(Option<LocalRequestMut>),
}

#[pyclass(module = "iceoryx2._iceoryx2")]
/// The `RequestMut` represents the object that contains the payload that the `Client` sends to the
/// `Server`.
pub struct RequestMut {
    pub(crate) value: Parc<RequestMutType>,
    pub(crate) request_payload_type_details: TypeStorage,
    pub(crate) response_payload_type_details: TypeStorage,
    pub(crate) request_header_type_details: TypeStorage,
    pub(crate) response_header_type_details: TypeStorage,
}

#[pymethods]
impl RequestMut {
    /// Shortens the payload to its first ``number_of_elements`` elements, so that only those are
    /// sent.
    ///
    /// It has no effect when ``number_of_elements`` is not smaller than the current number of
    /// elements. Fails when it is called for data types which are not a slice.
    pub fn truncate(&self, number_of_elements: usize) -> PyResult<()> {
        ensure(
            self.request_payload_type_details.kind == PayloadKind::Slice,
            "`truncate()` requires a `Slice` payload",
        )?;
        match &mut *self.value.lock() {
            RequestMutType::Ipc(Some(v)) => v.truncate(number_of_elements),
            RequestMutType::Local(Some(v)) => v.truncate(number_of_elements),
            _ => fatal_panic!(from "RequestMut::__truncate()",
                "Accessing a released request."),
        }
        Ok(())
    }

    #[getter]
    /// Returns the iceoryx2 internal `RequestHeader`
    pub fn header(&self) -> RequestHeader {
        match &*self.value.lock() {
            RequestMutType::Ipc(Some(v)) => RequestHeader(*v.header()),
            RequestMutType::Local(Some(v)) => RequestHeader(*v.header()),
            _ => fatal_panic!(from "RequestMut::header()", "Accessing a released request."),
        }
    }

    #[getter]
    /// Returns the address of the user defined request header as an `int`.
    /// `RequestMut.user_header` provides typed access.
    pub fn user_header_ptr(&self) -> usize {
        match &mut *self.value.lock() {
            RequestMutType::Ipc(Some(v)) => {
                (v.user_header_mut() as *mut CustomHeaderMarker) as usize
            }
            RequestMutType::Local(Some(v)) => {
                (v.user_header_mut() as *mut CustomHeaderMarker) as usize
            }
            _ => {
                fatal_panic!(from "RequestMut::user_header_ptr()", "Accessing a released request.")
            }
        }
    }

    #[getter]
    /// Returns the address of the user defined request payload as an `int`.
    /// `RequestMut.payload` provides typed access.
    pub fn payload_ptr(&self) -> usize {
        match &mut *self.value.lock() {
            RequestMutType::Ipc(Some(v)) => (v.payload_mut().as_mut_ptr()) as usize,
            RequestMutType::Local(Some(v)) => (v.payload_mut().as_mut_ptr()) as usize,
            _ => fatal_panic!(from "RequestMut::payload_ptr()", "Accessing a released request."),
        }
    }

    /// Releases the `RequestMut`.
    ///
    /// After this call the `RequestMut` is no longer usable!
    pub fn delete(&mut self) {
        match &mut *self.value.lock() {
            RequestMutType::Ipc(v) => {
                v.take();
            }
            RequestMutType::Local(v) => {
                v.take();
            }
        }
    }

    /// Sends the `RequestMut` to every connected `Server` of the `Service`.
    pub fn send(&self) -> PyResult<PendingResponse> {
        match &mut *self.value.lock() {
            RequestMutType::Ipc(v) => {
                let request = v.take().unwrap();
                Ok(PendingResponse {
                    value: Parc::new(PendingResponseType::Ipc(Some(
                        request
                            .send()
                            .map_err(|e| RequestSendError::new_err(format!("{e:?}")))?,
                    ))),
                    request_header_type_details: self.request_header_type_details.clone(),
                    request_payload_type_details: self.request_payload_type_details.clone(),
                    response_header_type_details: self.response_header_type_details.clone(),
                    response_payload_type_details: self.response_payload_type_details.clone(),
                })
            }
            RequestMutType::Local(v) => {
                let request = v.take().unwrap();
                Ok(PendingResponse {
                    value: Parc::new(PendingResponseType::Local(Some(
                        request
                            .send()
                            .map_err(|e| RequestSendError::new_err(format!("{e:?}")))?,
                    ))),
                    request_header_type_details: self.request_header_type_details.clone(),
                    request_payload_type_details: self.request_payload_type_details.clone(),
                    response_header_type_details: self.response_header_type_details.clone(),
                    response_payload_type_details: self.response_payload_type_details.clone(),
                })
            }
        }
    }

    /// Returns the payload of the request.
    ///
    /// It is a `Slice` when the payload type is a `Slice`, otherwise a `ctypes.POINTER` to the
    /// payload type.
    pub fn payload(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        let this = slf.borrow();
        payload_access::payload(
            slf.as_any(),
            &this.request_payload_type_details,
            this.payload_ptr(),
            this.header().number_of_elements(),
        )
    }

    /// Returns a `ctypes.POINTER` to the request header.
    pub fn user_header(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        let this = slf.borrow();
        payload_access::user_header(
            slf.as_any(),
            &this.request_header_type_details,
            this.user_header_ptr(),
        )
    }

    /// Returns the serialized flatbuffer data as bytes.
    ///
    /// Only available when the payload type is a `Flatbuffer`.
    pub fn payload_bytes(slf: &Bound<'_, Self>) -> PyResult<payload_access::ByteSlice> {
        let this = slf.borrow();
        let header = this.header();
        payload_access::payload_bytes(
            slf.as_any(),
            &this.request_payload_type_details,
            this.payload_ptr(),
            header.number_of_elements(),
            header.payload_offset(),
        )
    }

    /// Returns the root of the flatbuffer.
    ///
    /// Only available when the payload type is a `Flatbuffer`.
    pub fn payload_root(slf: &Bound<'_, Self>) -> PyResult<Py<PyAny>> {
        let this = slf.borrow();
        let header = this.header();
        payload_access::payload_root(
            slf.as_any(),
            &this.request_payload_type_details,
            this.payload_ptr(),
            header.number_of_elements(),
            header.payload_offset(),
        )
    }
}
