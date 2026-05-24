# NOTICE

This project's NEEWER BLE protocol implementation is derived from prior
reverse-engineering work by the following community projects. We thank them.

## NeewerLite (macOS, Swift) — canonical reverse-engineering

Source: https://github.com/keefo/NeewerLite
Author: Xu Lian ("keefo")
License: MIT

This project established the canonical BLE protocol for NEEWER RGB LED panels:
service UUID, characteristic UUIDs, command framing (`0x78` prefix + tag + len
+ payload + checksum), and the per-tag packet encoders for CCT, HSI, scene
modes, etc. Our Rust implementation in `src-tauri/src/lights/neewer.rs` follows
the same protocol bytes.

## NeewerLite-Python — cross-platform Python port

Source: https://github.com/taburineagle/NeewerLite-Python
Author: taburineagle
License: MIT

This project produced a cross-platform Python implementation derived from
NeewerLite (Swift) and explicitly tested with the NEEWER RGB660 PRO panel. Our
Rust port references its packet builders, the 67 ms throttle, and the
connection-staleness mitigation pattern.

---

The protocol itself (specific bytes sent over Bluetooth to interoperate with
NEEWER hardware) is factual reverse-engineering data and is not copyrighted
expression. The packet builders, throttle constants, and BLE characteristic
UUIDs in this repository are an independent Rust implementation based on the
documented protocol. The original projects' MIT licenses cover the source code
expressions of those algorithms; this NOTICE preserves attribution as a
courtesy and as required for any code that closely matches the upstream
structure.

## Full upstream license texts

### NeewerLite (keefo) — MIT License

```
MIT License

Copyright (c) 2020 keefo

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### NeewerLite-Python (taburineagle) — MIT License

```
MIT License

Copyright (c) 2021 taburineagle

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
