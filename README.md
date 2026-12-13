# commkit-diag-iso-14229-1

This crate implements Unified Diagnostic Services (UDS) for [commkit](https://github.com/commkit-rs/commkit). Each service defines typed requests and responses. `UdsClient` sends requests and matches replies, while `UdsServer` routes incoming requests to registered handlers.
