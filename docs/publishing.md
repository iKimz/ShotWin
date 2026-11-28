# Repository publishing

## GitHub About description

> Native Windows screenshot editor built in Rust, with region, window, and screen capture, live annotation previews, redaction, and Thai text support.

Suggested topics: windows, screenshot, annotation, screen-capture, rust.

## Before publishing

- Run format, Clippy, and the unit tests from the [README](../README.md). Run the [interactive smoke tests](development.md) on an unlocked Windows desktop.
- Shotwin is distributed under the MIT License. Include `LICENSE` in source and binary distributions.
- Review the first commit contents, especially untracked files. Include Cargo.lock and both workflows. Keep target output, screenshots from testing, settings, certificates, and credentials outside the repository.
- Push a `v*` tag to build and publish the standalone Windows x64 executable with its SHA-256 checksum, plus a portable ZIP with `shotwin.exe`, this README, the MIT license, and a ZIP checksum. The release workflow grants only `contents: write` to create the release.
- The portable executable is unsigned and can show a Windows publisher warning. For a signed MSIX release and packaged OCR, configure an appropriate trusted signing identity in CI; never put the certificate or password in Git.

---

# การเตรียมขึ้น GitHub

## คำอธิบายภาษาไทย

> โปรแกรมจับและแก้ภาพหน้าจอแบบ native บน Windows เขียนด้วย Rust รองรับการจับพื้นที่ หน้าต่าง และทั้งจอ พร้อมพรีวิวขณะวาด การปิดบังข้อมูล และข้อความภาษาไทย

## ก่อนเผยแพร่

- รัน format, Clippy และ unit tests ตาม [README](../README.md) แล้วทดสอบ capture จริงตาม [คู่มือพัฒนา](development.md)
- โปรเจกต์ใช้ MIT License ให้แนบไฟล์ `LICENSE` ทั้งใน source และไฟล์แจกจ่าย
- ตรวจไฟล์ก่อน commit แรก รวม Cargo.lock และ workflow ทั้งสองไฟล์ เก็บไฟล์ build ภาพทดสอบ settings ใบรับรอง และข้อมูลลับไว้นอก Git
- Push tag `v*` เพื่อ build และเผยแพร่ executable Windows x64 เป็นไฟล์เดี่ยวพร้อม SHA-256 checksum และ portable ZIP ซึ่งมี `shotwin.exe`, README, MIT license และ checksum ของ ZIP; workflow ขอสิทธิ์ `contents: write` เฉพาะการสร้าง Release
- executable ใน ZIP ยังไม่เซ็น อาจมีคำเตือนผู้เผยแพร่จาก Windows หากต้องการ MSIX ที่เซ็นและใช้ OCR แบบ packaged ให้ตั้งค่า signing identity ที่เชื่อถือได้ใน CI ห้ามเก็บ certificate หรือรหัสผ่านใน Git
