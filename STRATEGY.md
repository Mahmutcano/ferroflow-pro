# Ferroflow: Nasıl kazanırız? (Strateji notu, Aralık 2026)

## Tek cümle
Otomasyon ajansları ve freelancer'lar için **kendi sunucunda, tek dosyada çalışan, beyaz etiketlenebilir yapay zekâ otomasyon motoru.** Altına hücum edenlere kürek satıyoruz.

## Rakiplerin bugünkü durumu (Aralık 2026'da kontrol edildi)
| | Fiyat modeli | Zayıf nokta |
|---|---|---|
| **n8n** | Bulutta Starter €20/ay ile 2.500 çalıştırma ve Pro €50/ay ile 10.000 çalıştırma (yıllık). Business €667/ay, yalnızca self-host. | Self-host sürümünün lisansı "Sustainable Use License", yani OSI onaylı açık kaynak değil. Ücretli self-host lisansı her gün n8n'in lisans sunucusuna çalıştırma sayısı bildiriyor. |
| **Make** | Ağustos 2025'ten beri kredi bazlı: her modül çalışması kredi yakıyor. Core yıllık $9/ay ile 10.000 kredi. | Çok adımlı senaryolar krediyi hızla bitiriyor. 20 adımlı bir senaryo ayda 500 kez çalışırsa 10.000 kredilik paketin tamamı gidiyor. |
| **Zapier** | Görev bazlı, Professional yıllık $19.99/ay. 2026'da yapay zekâ adımları, kod ve SDK da görev sayacına dahil edildi. | Ölçek büyüdükçe en pahalı seçenek. Kendi sunucunda çalıştırma imkânı yok. |

Kaynaklar: n8n.io/pricing, make.com/pricing, zapier.com/pricing ve bunları Eylül–Aralık 2026 arasında kontrol eden bağımsız karşılaştırmalar.

## Fark yarattığımız 5 nokta
1. **Kurulum = tek dosya.** Yaklaşık 16 MB, Docker bile gerekmez. Ajans müşterinin 5 dolarlık sunucusuna kurar ve geçer. Ölçülen değerler: ~13 MB RAM, saniyede yaklaşık 600 çalıştırma.
2. **Adil fiyat.** Çalıştırma ya da adım başına ücret yok. Sunucu başına sabit lisans alıyoruz, çünkü müşterinin ödediği para sunucunun kendisi.
3. **Beyaz etiket.** Ajans kendi logosu ve markasıyla müşteriye satar. n8n ve Make bunu ucuza vermiyor. Ajansın gerçek ihtiyacı bu.
4. **Yapay zekâ sağlayıcısından bağımsız.** OpenAI, Anthropic, yerel Ollama ve Groq aynı adımdan çalışıyor. Gizli verisi olan müşteri (hastane, hukuk bürosu) yerel modelle çalıştırabilir. KVKK ve GDPR satışında bu önemli bir argüman.
5. **n8n kullanıcısı yabancılık çekmez.** Editör n8n gibi: soldan sağa akış, üç panelli adım ekranı, alanı sürükleyip bırakma, `{{ $json.x }}` ifadeleri. Kod adımı sandbox'ta (Rhai) çalışıyor, kimlik bilgileri AES-256 ile şifreli.

## Kime satıyoruz (sırayla)
1. **Otomasyon freelancer'ları ve ajansları.** Upwork'te "n8n/Make expert" diye iş alan binlerce kişi var. Onlara "müşterine kendi markanla kur" lisansı satıyoruz.
2. **KOBİ'ler ve Türkiye pazarı.** Hazır şablonlarla geliyoruz: e-ticaret sipariş bildirimi, WhatsApp/Telegram, e-fatura ve muhasebe entegrasyonu.
3. **Veri gizliliği hassas sektörler.** Yerel LLM ile tamamen kapalı ağda çalışan kurulum.

## Önerilen fiyat (test edilecek)
| Paket | Fiyat | İçerik |
|---|---|---|
| Community | Ücretsiz | Tek kullanıcı, tüm adımlar, sınırsız çalıştırma |
| Pro (sunucu başı) | $29/ay veya $290/yıl | Çoklu kullanıcı, şifreli kasa, sürüm geçmişi, e-posta desteği |
| Agency | $149/ay | 10 müşteri kurulumu, beyaz etiket, merkezi yönetim paneli |
| Cloud (biz barındırırız) | $19/ay'dan başlar | Barındırma + yedekleme |

Lisans önerisi: Çekirdek **AGPL-3.0**, beyaz etiket ve ekip özellikleri ticari lisans. Böylece "gerçek açık kaynak" diyebiliriz, ama büyük bir şirket kodu alıp bulut hizmeti olarak satamaz.

## Yeni: "Yaz, kursun" + n8n'den tek tıkla geçiş
- **Prompt ile otomasyon:** Kullanıcı ne istediğini Türkçe yazar, AI adımları kurar; kullanıcı önce önizler, sonra "Tut" der. Hata olursa "AI ile düzelt". n8n'de bu özellik bulut planlarına bağlı; bizde kendi sunucunda, istersen ücretsiz yerel modelle (Ollama) çalışıyor.
- **n8n içe aktarma:** n8n'den kopyala, Ferroflow'a yapıştır. AI Agent'ın modeli, hafızası ve araçları dahil taşınıyor; taşınamayan her şey uyarı olarak listeleniyor. Satış konuşması: "Mevcut n8n akışlarını 1 dakikada taşı."

## 90 günlük yol haritası
- **Ay 1 (kısmen yapıldı):** Şifreli kimlik bilgisi kasası ✔, araç çağıran ve hafızalı AI Agent ✔, 12 uygulama adımı ✔. Kalan: OAuth bağlantıları (Google, Slack), uygulama adımlarını gerçek hesaplarla test, 20 hazır şablon.
- **Ay 2:** n8n workflow içe aktarıcı (geçişi kolaylaştırmak için en güçlü silah), çoklu kullanıcı, beyaz etiket teması.
- **Ay 3:** GitHub'da açık kaynak lansmanı, Product Hunt ve Hacker News'te "Show HN", ilk 10 ajansla ücretli pilot.

## Dürüst riskler
- n8n'in yüzlerce hazır entegrasyonu var, bizde 12 uygulama adımı ve HTTP adımı var. Bu açığı **şablonlar ve n8n içe aktarıcıyla** kapatacağız. Her servis için ayrı eklenti yazmayacağız.
- Tek kişilik bir ekibin destek yükü büyük. Bu yüzden önce az sayıda ve ücretli ajansla başlıyoruz.
