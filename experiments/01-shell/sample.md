# Fiyat takibi

Rakip mağazaların **halka açık** ürün fiyatlarını izler. Değişimi *bir saat içinde* gösterir. Ayrıntı [plan belgesinde](plan.md) durur.

## Bütçe

- Aylık sınır 40 dolar
- Uyarı eşiği `%80`
  - E-posta ile bildirim

| Mağaza | Ürün sayısı | Durum |
|---|---|---|
| Kuzey | 120 | Hazır |
| Liman | 85 | Bekliyor |

## Yapılacaklar

- [x] Fiyat kaynağını seç
- [ ] Bütçe dolduğunda ne olacağını yaz

> Karar: Bütçe dolduğunda kullanıcıya sorulur.

```python
def limit_reached(spent, limit):
    return spent >= limit
```
