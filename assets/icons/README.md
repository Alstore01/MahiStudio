# Ikon MahiStudio

Mahi adalah maskot ngengat robotik dengan dua antena biru, visor berbentuk M, dan kerah sayap berpengait kuning. Pratinjau ketiga versinya ada di [preview.png](preview.png).

| Penggunaan | Berkas |
| --- | --- |
| Windows | [mahistudio.ico](mahistudio.ico) berisi 10 ukuran dari 16 hingga 256 px |
| macOS | [mahistudio.icns](mahistudio.icns) berisi 11 varian hingga 1024 px, termasuk Retina |
| Linux | [PNG transparan](png/) sesuai ukuran tampilan. Saat memasang ikon, gunakan nama `mahistudio.png` di direktori ukuran yang sesuai |
| Panel dan kontrol | [97 ikon SVG kustom](index.html), dirasterisasi dengan resvg sesuai warna antarmuka |

## Sumber

[Master transparan](source/mahi.png) berukuran 1254 × 1254 px mengikuti maskot yang dipilih untuk MahiStudio. Versi kecil digambar ulang khusus untuk keterbacaan pada 16–32 px. Paket aplikasi memakai PNG dan ikon kontrol disematkan ke biner Rust dari direktori [studio](studio/). Setiap desain memiliki geometri sendiri pada bidang 24 × 24. Warna garis utama `#dce3f6` dan aksen `#8d9aff` menyesuaikan palet pada saat aplikasi berjalan.
