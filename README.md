# QR Studio Pro

Rust ile yazilmis gelismis masaustu QR kod studyo uygulamasi.

## Ozellikler

- Canli QR onizleme
- Metin, URL, e-posta, telefon, SMS, Wi-Fi, vCard, konum, WhatsApp ve etkinlik sablonlari
- Modul sekli, gradient, finder accent ve seffaf arka plan destegi
- Merkez logo yerlestirme
- Tarama puani ve kalite uyarilari
- PNG ve SVG disa aktarma
- Toplu uretilen QR'lari klasore batch export

## Batch formati

Her satira bir kayit yaz:

```text
isim|icerik
kampanya-istanbul|https://example.com/istanbul
```

`|` koymazsan satirin tamami icerik kabul edilir.

## Calistirma

```bash
cargo run
```

## Not

Bu makinede yerel `rustc.exe` guvenlik ilkesi nedeniyle bloklu. Bu nedenle dogrudan Windows `cargo run` yerine Docker icinde derleyip Windows hedefli `.exe` olusturarak dogrulama yapildi.
