use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Turkish,
    #[default]
    English,
    Romanian,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::Turkish => "Türkçe",
            Self::English => "English",
            Self::Romanian => "Română",
        }
    }
}

pub fn default_system_prompt(language: Language) -> &'static str {
    match language {
        Language::Turkish => {
            "Yanıtları türkçe yaz. markdown olarak syntax kullan. rumence metinleri mavi renkte yaz. telaffuz yazma."
        }
        Language::English => {
            "Write replies in English. Use Markdown syntax. Show Romanian text in blue. Do not include pronunciation guides."
        }
        Language::Romanian => {
            "Răspunde în limba română. Folosește sintaxa Markdown. Afișează textul românesc cu albastru. Nu include indicații de pronunție."
        }
    }
}

const TRANSLATIONS: &[(&str, &str, &str)] = &[
    (
        "Açık temaya geç",
        "Switch to light theme",
        "Treci la tema luminoasă",
    ),
    ("AI hatası.", "AI error.", "Eroare AI."),
    (
        "AI paneli bu sunucudaki modelleri listeler. Yanıtlar kalın, italik ve renkli kod bloklarıyla Markdown olarak biçimlendirilir; HTML içerik de gösterilir. Uzun sohbetlerde yalnızca son mesajlar gönderilir.",
        "The AI panel lists models on this server. Replies support Markdown, including bold text, italics, and syntax-highlighted code; HTML content is also rendered. Only recent messages are sent in long chats.",
        "Panoul AI listează modelele de pe acest server. Răspunsurile acceptă Markdown, inclusiv text aldin, cursiv și blocuri de cod evidențiate; conținutul HTML este afișat, de asemenea. În conversațiile lungi sunt trimise doar mesajele recente.",
    ),
    (
        "AI paneli Ollama'nın /api/chat uç noktasına akışlı istek gönderir; yanıt Markdown ve HTML biçiminde, renkli kod bloklarıyla gösterilir. Sunucu ve model Ayarlar'da, Ayarlar da Menü'de bulunur.",
        "The AI panel streams requests to Ollama's /api/chat endpoint. Replies are rendered as Markdown and HTML, with syntax-highlighted code blocks. Configure the server and model in Settings, available from the Menu.",
        "Panoul AI trimite cereri în flux către endpointul /api/chat al Ollama. Răspunsurile sunt afișate ca Markdown și HTML, cu blocuri de cod evidențiate. Configurați serverul și modelul în Setări, accesibile din Meniu.",
    ),
    (
        "AI yanıtı tamamlandı.",
        "AI response complete.",
        "Răspunsul AI s-a încheiat.",
    ),
    (
        "AI yanıtı durduruldu.",
        "AI response stopped.",
        "Răspunsul AI a fost oprit.",
    ),
    (
        "Aşağıya bir mesaj yazın; yanıt “{model}” modelinden akış olarak gelir.",
        "Enter a message below to get a streamed response from “{model}”.",
        "Scrieți un mesaj mai jos pentru a primi un răspuns în flux de la modelul „{model}”.",
    ),
    ("Ayarlar", "Settings", "Setări"),
    ("Ayarlar…", "Settings…", "Setări…"),
    (
        "Ayarlar bölümünde bir Ollama modeli belirtin.",
        "Select an Ollama model in Settings.",
        "Selectați un model Ollama în Setări.",
    ),
    ("Bağlantı", "Link", "Link"),
    ("Bağlantı sına", "Test connection", "Testează conexiunea"),
    (
        "Bağlantı sınanıyor…",
        "Checking connection…",
        "Se verifică conexiunea…",
    ),
    ("bağlı", "connected", "conectat"),
    ("bağlı değil", "not connected", "neconectat"),
    ("bilinmiyor", "unknown", "necunoscut"),
    ("Başlık", "Heading", "Titlu"),
    ("Başlık 1", "Heading 1", "Titlu 1"),
    ("Başlık 2", "Heading 2", "Titlu 2"),
    ("Düzenle", "Edit", "Editează"),
    ("Farklı kaydet…", "Save as…", "Salvează ca…"),
    (
        "Gelişmiş sentez ayarlarını kullan",
        "Use advanced synthesis settings",
        "Folosește setările avansate de sinteză",
    ),
    ("Görünüm", "Appearance", "Aspect"),
    ("Gözat…", "Browse…", "Răsfoiește…"),
    ("Gönder", "Send", "Trimite"),
    (
        "Gürültü ölçeği (noise_scale)",
        "Noise scale (noise_scale)",
        "Nivel de zgomot (noise_scale)",
    ),
    (
        "Gürültü genişliği (noise_w)",
        "Noise width (noise_w)",
        "Lățimea zgomotului (noise_w)",
    ),
    ("Hakkında", "About", "Despre"),
    (
        "Her ses için <ad>.onnx ve <ad>.onnx.json dosyalarını bu klasöre koyun. Boş bırakılırsa çalışma dizinindeki voices klasörü kullanılır; göreli yollar çalışma dizinine göre çözülür.",
        "Place both <name>.onnx and <name>.onnx.json files in this folder. If left empty, the voices folder in the working directory is used; relative paths are resolved from the working directory.",
        "Puneți atât fișierul <nume>.onnx, cât și <nume>.onnx.json în acest folder. Dacă este lăsat gol, se folosește folderul voices din directorul de lucru; căile relative sunt rezolvate în raport cu directorul de lucru.",
    ),
    (
        "HTML içeriği tarayıcıdaki gibi gösterilir.",
        "HTML content is rendered like in a browser.",
        "Conținutul HTML este afișat ca într-un browser.",
    ),
    (
        "İmlecin olduğu yere ekle",
        "Insert at the cursor",
        "Inserează la poziția cursorului",
    ),
    ("Kayıt ediliyor…", "Saving…", "Se salvează…"),
    ("Kaydet (Ctrl+S)", "Save (Ctrl+S)", "Salvează (Ctrl+S)"),
    ("Kaydet", "Save", "Salvează"),
    ("Kaydedildi.", "Saved.", "Salvat."),
    ("Kaydediliyor…", "Saving…", "Se salvează…"),
    ("Klasör", "Folder", "Folder"),
    (
        "Klasör hazır: {path}",
        "Folder ready: {path}",
        "Folderul este gata: {path}",
    ),
    ("Klasör oluştur", "Create folder", "Creează folderul"),
    ("Klasörü oluştur", "Create folder", "Creează folderul"),
    ("Koyu tema", "Dark theme", "Temă întunecată"),
    ("Konuş", "Speak", "Vorbește"),
    (
        "Konuş panelini göster",
        "Show Speak panel",
        "Afișează panoul Vorbește",
    ),
    (
        "Konuş sekmesini aç",
        "Open Speak tab",
        "Deschide fila Vorbește",
    ),
    ("Konuş sekmesi", "Speak tab", "Fila Vorbește"),
    ("Konuşma", "Speech", "Vorbire"),
    ("Konuşma hızı", "Speech rate", "Viteza vorbirii"),
    ("Kopyala", "Copy", "Copiază"),
    (
        "Klasör oluşturulamadı: {error}",
        "Could not create folder: {error}",
        "Nu s-a putut crea folderul: {error}",
    ),
    ("Madde listesi", "Bulleted list", "Listă cu marcatori"),
    ("Markdown", "Markdown", "Markdown"),
    (
        "Markdown notu aç…",
        "Open Markdown note…",
        "Deschide o notă Markdown…",
    ),
    (
        "Markdown notunuzu buraya yazın…",
        "Write your Markdown note here…",
        "Scrieți nota Markdown aici…",
    ),
    (
        "Markdown ve HTML biçimlendirilir.",
        "Markdown and HTML are rendered.",
        "Markdown și HTML sunt formatate.",
    ),
    ("Mesaj", "Message", "Mesaj"),
    ("Metin", "Text", "Text"),
    ("Model", "Model", "Model"),
    ("Model seçin", "Select a model", "Selectați un model"),
    ("Model yükleniyor…", "Loading model…", "Se încarcă modelul…"),
    ("Not Defteri", "Notebook", "Notițe"),
    (
        "Not Defteri sekmesini aç",
        "Open Notebook tab",
        "Deschide fila Notițe",
    ),
    (
        "Not defteri panelini göster",
        "Show Notebook panel",
        "Afișează panoul Notițe",
    ),
    ("Not bulunamadı", "No notes found", "Nu s-au găsit notițe"),
    ("Not seçin", "Select a note", "Selectați o notă"),
    ("Not sil", "Delete note", "Șterge nota"),
    ("Not yüklendi.", "Note loaded.", "Notița a fost încărcată."),
    ("Not oluşturuldu.", "Note created.", "Notița a fost creată."),
    ("Notu farklı kaydet", "Save note as", "Salvează nota ca"),
    ("Numaralı liste", "Numbered list", "Listă numerotată"),
    ("Ollama", "Ollama", "Ollama"),
    ("Ollama bağlı", "Ollama connected", "Ollama conectat"),
    (
        "Ollama bağlı değil",
        "Ollama not connected",
        "Ollama neconectat",
    ),
    (
        "Ollama durumu bilinmiyor",
        "Ollama status unknown",
        "Starea Ollama este necunoscută",
    ),
    (
        "Ollama bağlantısı kontrol ediliyor…",
        "Checking Ollama connection…",
        "Se verifică conexiunea Ollama…",
    ),
    (
        "Ollama hata döndürdü: {error}",
        "Ollama returned an error: {error}",
        "Ollama a returnat o eroare: {error}",
    ),
    ("Oynatma", "Playback", "Redare"),
    (
        "Önce metni seçin.",
        "Select some text first.",
        "Selectați mai întâi un text.",
    ),
    ("Önizleme", "Preview", "Previzualizare"),
    (
        "Önizlenecek metin yok.",
        "There is no text to preview.",
        "Nu există text de previzualizat.",
    ),
    ("Paneli gizle", "Hide panel", "Ascunde panoul"),
    ("Pano boş.", "Clipboard is empty.", "Clipboardul este gol."),
    (
        "Pano okunamadı: {error}",
        "Could not read the clipboard: {error}",
        "Nu s-a putut citi clipboardul: {error}",
    ),
    ("Pano", "Clipboard", "Clipboard"),
    ("Rumence:", "Romanian:", "Română:"),
    (
        "Rumence harfler:",
        "Romanian characters:",
        "Caractere românești:",
    ),
    (
        "Seçili metni konuş",
        "Speak selected text",
        "Vorbește textul selectat",
    ),
    (
        "Seçili metni kopyala",
        "Copy selected text",
        "Copiază textul selectat",
    ),
    ("Ses", "Voice", "Voce"),
    ("Ses düzeyi", "Volume", "Volum"),
    (
        "Ses klasörünü seç",
        "Select voice folder",
        "Selectează folderul de voci",
    ),
    (
        "Ses klasöründe .onnx bulunamadı",
        "No .onnx voices found in this folder",
        "Nu s-au găsit voci .onnx în acest folder",
    ),
    ("Ses seçin", "Select a voice", "Selectați o voce"),
    ("Ses seviyesi", "Volume", "Volum"),
    ("Sistem istemi", "System prompt", "Prompt de sistem"),
    (
        "Sohbet temizlendi.",
        "Chat cleared.",
        "Conversația a fost ștearsă.",
    ),
    ("Sohbeti temizle", "Clear chat", "Șterge conversația"),
    ("Sohbet", "Chat", "Conversație"),
    ("Sunucu", "Server", "Server"),
    ("Tamam", "OK", "OK"),
    ("Temizle", "Clear", "Șterge"),
    ("Üstü çizili", "Strikethrough", "Tăiat"),
    (
        "Varsayılana dön",
        "Restore default",
        "Restabilește valoarea implicită",
    ),
    ("WAV olarak kaydet…", "Save as WAV…", "Salvează ca WAV…"),
    ("WAV ses dosyası", "WAV audio file", "Fișier audio WAV"),
    ("Yeni not", "New note", "Notă nouă"),
    (
        "Yeni not oluşturuldu.",
        "New note created.",
        "A fost creată o notă nouă.",
    ),
    (
        "Yerel AI · Piper TTS",
        "Local AI · Piper TTS",
        "AI local · Piper TTS",
    ),
    (
        "Yerel modelle sohbet",
        "Chat with a local model",
        "Conversație cu un model local",
    ),
    ("Yerel model", "Local model", "Model local"),
    (
        "Yerel modele bir mesaj yazın…",
        "Write a message to the local model…",
        "Scrieți un mesaj pentru modelul local…",
    ),
    ("Yapıştır", "Paste", "Lipește"),
    ("Yenile", "Refresh", "Reîmprospătează"),
    ("Yatay çizgi", "Horizontal rule", "Linie orizontală"),
    ("Çıkış", "Exit", "Ieșire"),
    (
        "Çok konuşmacılı modeller",
        "Multi-speaker models",
        "Modele cu mai mulți vorbitori",
    ),
    (
        "Çok konuşmacılı modellerde konuşmacı kimliği kullan",
        "Use speaker ID for multi-speaker models",
        "Folosește ID-ul vorbitorului pentru modelele cu mai mulți vorbitori",
    ),
    (
        "Gürültü ayarları kapalıyken modelin varsayılanları kullanılır.",
        "When disabled, the model's defaults are used.",
        "Când este dezactivat, sunt folosite valorile implicite ale modelului.",
    ),
    (
        "Gürültü değerleri sesin tonunu ve ritmini etkiler. Kapalıyken modelin kendi varsayılanları kullanılır.",
        "These values affect the voice tone and rhythm. When disabled, the model's defaults are used.",
        "Aceste valori influențează tonul și ritmul vocii. Când sunt dezactivate, se folosesc valorile implicite ale modelului.",
    ),
    (
        "1.00 normal hızdır; 2.00 iki kat hızlı okur. Değer Piper'ın length_scale ayarına dönüştürülür.",
        "1.00 is normal speed; 2.00 reads twice as fast. The value is converted to Piper's length_scale setting.",
        "1,00 este viteza normală; 2,00 citește de două ori mai repede. Valoarea este convertită în setarea length_scale a Piper.",
    ),
    (
        "Bir ses için <name>.onnx ve <name>.onnx.json dosyaları gerekir.",
        "Each voice requires <name>.onnx and <name>.onnx.json files.",
        "Fiecare voce necesită fișierele <name>.onnx și <name>.onnx.json.",
    ),
    (
        "Bağlam penceresi (num_ctx)",
        "Context window (num_ctx)",
        "Fereastră de context (num_ctx)",
    ),
    ("Mesajı gönder", "Send message", "Trimite mesajul"),
    (
        "Enter: yeni satır · Ctrl+Enter: gönder · Seçip sağ tıklayın",
        "Enter: new line · Ctrl+Enter: send · Select text and right-click",
        "Enter: rând nou · Ctrl+Enter: trimite · Selectați textul și faceți clic dreapta",
    ),
    ("Durdur", "Stop", "Oprește"),
    (
        "Konuşulacak metni buraya yazın veya yapıştırın (Ctrl+V)…",
        "Type or paste text to speak here (Ctrl+V)…",
        "Tastați sau lipiți aici textul de rostit (Ctrl+V)…",
    ),
    (
        "Kısayol: Ctrl+Enter ile konuş.",
        "Shortcut: press Ctrl+Enter to speak.",
        "Scurtătură: apăsați Ctrl+Enter pentru a vorbi.",
    ),
    ("Ollama model", "Ollama model", "Model Ollama"),
    (
        "WAV dışa aktarma iptal edildi.",
        "WAV export cancelled.",
        "Exportul WAV a fost anulat.",
    ),
    (
        "Oynatma başlatılamadı.",
        "Playback could not be started.",
        "Nu s-a putut porni redarea.",
    ),
    ("Durduruldu.", "Stopped.", "Oprit."),
    (
        "Konuşma tamamlandı.",
        "Speech complete.",
        "Vorbirea s-a încheiat.",
    ),
    (
        "AI yanıtı bekleniyor…",
        "Waiting for AI response…",
        "Se așteaptă răspunsul AI…",
    ),
    (
        "Yanıt bekleniyor…",
        "Waiting for a response…",
        "Se așteaptă un răspuns…",
    ),
    ("(boş yanıt)", "(empty response)", "(răspuns gol)"),
    ("Açık tema", "Light theme", "Temă luminoasă"),
    (
        "AI sohbeti (ana panel)",
        "AI chat (main panel)",
        "Chat AI (panoul principal)",
    ),
    ("AI Sohbeti", "AI Chat", "Chat AI"),
    ("AI (Ollama)", "AI (Ollama)", "AI (Ollama)"),
    ("Arayüz dili", "Interface language", "Limba interfeței"),
    ("Asistan", "Assistant", "Asistent"),
    ("Bağlantıyı sına", "Test connection", "Testează conexiunea"),
    (
        "Dosya okunamadı: {error}",
        "Could not read the file: {error}",
        "Nu s-a putut citi fișierul: {error}",
    ),
    (
        "Dışa aktarılacak metin boş.",
        "There is no text to export.",
        "Nu există text de exportat.",
    ),
    (
        "Farklı kaydedildi.",
        "Saved as a new file.",
        "Salvat ca fișier nou.",
    ),
    ("Hata.", "Error.", "Eroare."),
    ("Hazır.", "Ready.", "Gata."),
    ("Hoparlör ID", "Speaker ID", "ID vorbitor"),
    (
        "Hoparlör kimliği kullan (çok konuşmacılı modeller)",
        "Use speaker ID (multi-speaker models)",
        "Folosește ID-ul vorbitorului (modele cu mai mulți vorbitori)",
    ),
    ("Hücre 1", "Cell 1", "Celulă 1"),
    ("Hücre 2", "Cell 2", "Celulă 2"),
    ("Kalın", "Bold", "Aldin"),
    ("Kod", "Code", "Cod"),
    ("Kod bloğu", "Code block", "Bloc de cod"),
    (
        "Konuşulacak veya kopyalanacak metni seçin.",
        "Select text to speak or copy.",
        "Selectați textul de rostit sau copiat.",
    ),
    (
        "Konuşulacak metin boş.",
        "There is no text to speak.",
        "Nu există text de rostit.",
    ),
    (
        "Konuşuyor… ({seconds} sn)",
        "Speaking… ({seconds} sec)",
        "Se vorbește… ({seconds} sec)",
    ),
    (
        "“{voice}” ile sentezleniyor…",
        "Synthesizing with “{voice}”…",
        "Se sintetizează cu „{voice}”…",
    ),
    (
        "“{voice}” modeli yükleniyor…",
        "Loading “{voice}” model…",
        "Se încarcă modelul „{voice}”…",
    ),
    (
        "“{voice}” için .onnx.json bulunamadı: {path}",
        "Missing .onnx.json for “{voice}”: {path}",
        "Lipsește fișierul .onnx.json pentru „{voice}”: {path}",
    ),
    (
        "“{voice}” için model ayarı bulunamadı. Beklenen dosya: {path}",
        "Model configuration for “{voice}” was not found. Expected file: {path}",
        "Configurația modelului „{voice}” nu a fost găsită. Fișier așteptat: {path}",
    ),
    (
        "“{voice}” modeli yüklenemedi: {error}",
        "Could not load “{voice}” model: {error}",
        "Nu s-a putut încărca modelul „{voice}”: {error}",
    ),
    (
        "“{model}” yanıtlıyor…",
        "“{model}” is responding…",
        "„{model}” răspunde…",
    ),
    (
        "“{model}” modeli bulunamadı. Terminalde `ollama pull {model}` çalıştırın.",
        "Model “{model}” was not found. Run `ollama pull {model}` in a terminal.",
        "Modelul „{model}” nu a fost găsit. Rulați `ollama pull {model}` în terminal.",
    ),
    (
        "Modelleri yenile",
        "Refresh models",
        "Reîmprospătează modelele",
    ),
    (
        "Model listesi okunamadı: {error}",
        "Could not read the model list: {error}",
        "Nu s-a putut citi lista de modele: {error}",
    ),
    (
        "Model ses üretmedi.",
        "The model did not produce audio.",
        "Modelul nu a generat audio.",
    ),
    ("Not açıldı.", "Note opened.", "Notița a fost deschisă."),
    (
        "Not oluşturulamadı: {error}",
        "Could not create the note: {error}",
        "Nu s-a putut crea notița: {error}",
    ),
    (
        "Not kopyalanamadı: {error}",
        "Could not copy the note: {error}",
        "Nu s-a putut copia notița: {error}",
    ),
    (
        "Not okunamadı: {error}",
        "Could not read the note: {error}",
        "Nu s-a putut citi notița: {error}",
    ),
    (
        "Not kaydedilemedi: {error}",
        "Could not save the note: {error}",
        "Nu s-a putut salva notița: {error}",
    ),
    (
        "Not silinemedi: {error}",
        "Could not delete the note: {error}",
        "Nu s-a putut șterge notița: {error}",
    ),
    ("Not", "Note", "Notiță"),
    (
        "Otomatik kayıt açık.",
        "Autosave is on.",
        "Salvarea automată este activată.",
    ),
    (
        "Ollama isteği zaman aşımına uğradı ({url}). Model yükleniyor olabilir; tekrar deneyin.",
        "Ollama request timed out ({url}). The model may be loading; try again.",
        "Cererea Ollama a expirat ({url}). Modelul poate fi în curs de încărcare; încercați din nou.",
    ),
    (
        "Ollama'ya bağlanılamadı ({url}). Ollama çalışıyor mu? Terminalde `ollama serve` deneyin.",
        "Could not connect to Ollama ({url}). Is Ollama running? Try `ollama serve` in a terminal.",
        "Nu s-a putut conecta la Ollama ({url}). Rulează Ollama? Încercați `ollama serve` în terminal.",
    ),
    (
        "Ollama isteği başarısız: {error}",
        "Ollama request failed: {error}",
        "Cererea Ollama a eșuat: {error}",
    ),
    (
        "Ollama belleği yetersiz görünüyor (HTTP {status}). Daha küçük bir model ya da daha düşük bağlam boyutu deneyin.\n{body}",
        "Ollama appears to have insufficient memory (HTTP {status}). Try a smaller model or lower context size.\n{body}",
        "Ollama pare să nu aibă suficientă memorie (HTTP {status}). Încercați un model mai mic sau o dimensiune de context mai redusă.\n{body}",
    ),
    (
        "Ollama yanıtı: HTTP {status}.",
        "Ollama response: HTTP {status}.",
        "Răspuns Ollama: HTTP {status}.",
    ),
    (
        "Ollama yanıtı: HTTP {status}.\n{body}",
        "Ollama response: HTTP {status}.\n{body}",
        "Răspuns Ollama: HTTP {status}.\n{body}",
    ),
    (
        "Ollama model listesi: HTTP {status}",
        "Ollama model list: HTTP {status}",
        "Listă de modele Ollama: HTTP {status}",
    ),
    (
        "Ollama'ya ulaşılamıyor",
        "Ollama is unreachable",
        "Ollama nu poate fi accesat",
    ),
    (
        "Önce bir ses seçin.",
        "Select a voice first.",
        "Selectați mai întâi o voce.",
    ),
    (
        "Panodan {count} karakter yapıştırıldı.",
        "Pasted {count} characters from the clipboard.",
        "Au fost lipite {count} caractere din clipboard.",
    ),
    (
        "Sentez hatası: {error}",
        "Synthesis error: {error}",
        "Eroare de sinteză: {error}",
    ),
    (
        "Sentezleniyor… {done}/{total}",
        "Synthesizing… {done}/{total}",
        "Se sintetizează… {done}/{total}",
    ),
    (
        "Ses çıkışı açılamadı: {error}",
        "Could not open audio output: {error}",
        "Nu s-a putut deschide ieșirea audio: {error}",
    ),
    (
        "Ses çıkışı kullanılamıyor.",
        "Audio output is unavailable.",
        "Ieșirea audio nu este disponibilă.",
    ),
    (
        "Ses kanalı oluşturulamadı: {error}",
        "Could not create audio channel: {error}",
        "Nu s-a putut crea canalul audio: {error}",
    ),
    (
        "Ses klasörü okunamadı: {error}",
        "Could not read the voice folder: {error}",
        "Nu s-a putut citi folderul de voci: {error}",
    ),
    (
        "Sohbet geçmişi okunamadı ({path}): {error}",
        "Could not read chat history ({path}): {error}",
        "Nu s-a putut citi istoricul conversației ({path}): {error}",
    ),
    (
        "Sohbet geçmişi çözümlenemedi: {error}",
        "Could not parse chat history: {error}",
        "Nu s-a putut analiza istoricul conversației: {error}",
    ),
    (
        "Sohbet geçmişi klasörü oluşturulamadı: {error}",
        "Could not create the chat history folder: {error}",
        "Nu s-a putut crea folderul istoricului conversației: {error}",
    ),
    (
        "Sohbet geçmişi serileştirilemedi: {error}",
        "Could not serialize chat history: {error}",
        "Nu s-a putut serializa istoricul conversației: {error}",
    ),
    (
        "Sohbet geçmişi yazılamadı: {error}",
        "Could not write chat history: {error}",
        "Nu s-a putut scrie istoricul conversației: {error}",
    ),
    (
        "Sohbet geçmişi kaydedilemedi: {error}",
        "Could not save chat history: {error}",
        "Nu s-a putut salva istoricul conversației: {error}",
    ),
    (
        "Seçilen metin boş.",
        "The selected text is empty.",
        "Textul selectat este gol.",
    ),
    (
        "Seçili metin panoya kopyalandı.",
        "Selected text copied to clipboard.",
        "Textul selectat a fost copiat în clipboard.",
    ),
    (
        "Seçili metin panodan okunamadı: {error}",
        "Could not read selected text from the clipboard: {error}",
        "Nu s-a putut citi textul selectat din clipboard: {error}",
    ),
    ("Son WAV: {path}", "Last WAV: {path}", "Ultimul WAV: {path}"),
    (
        "Son WAV: {path} ({seconds} sn)",
        "Saved WAV: {path} ({seconds} sec)",
        "WAV salvat: {path} ({seconds} sec)",
    ),
    (
        "TTS modeli kullanılamıyor.",
        "TTS model is unavailable.",
        "Modelul TTS nu este disponibil.",
    ),
    (
        "Tokio çalışma zamanı başlatılamadı: {error}",
        "Could not start the Tokio runtime: {error}",
        "Nu s-a putut porni runtime-ul Tokio: {error}",
    ),
    (
        "WAV oluşturulamadı: {error}",
        "Could not create WAV: {error}",
        "Nu s-a putut crea fișierul WAV: {error}",
    ),
    (
        "WAV oluşturuluyor: {path}",
        "Creating WAV: {path}",
        "Se creează WAV: {path}",
    ),
    (
        "WAV klasörü oluşturulamadı: {error}",
        "Could not create the WAV folder: {error}",
        "Nu s-a putut crea folderul WAV: {error}",
    ),
    (
        "WAV kaydedildi: {path} ({seconds} sn)",
        "WAV saved: {path} ({seconds} sec)",
        "WAV salvat: {path} ({seconds} sec)",
    ),
    (
        "WAV tamamlanamadı: {error}",
        "Could not finalize WAV: {error}",
        "Nu s-a putut finaliza fișierul WAV: {error}",
    ),
    (
        "WAV yazılamadı: {error}",
        "Could not write WAV: {error}",
        "Nu s-a putut scrie fișierul WAV: {error}",
    ),
    (
        "Yalnızca son mesajlar gönderilir.",
        "Only recent messages are sent.",
        "Sunt trimise doar mesajele recente.",
    ),
    (
        "Yanıt akışı kesildi: {error}",
        "Response stream interrupted: {error}",
        "Fluxul răspunsului a fost întrerupt: {error}",
    ),
    (
        "Yanıtlar Markdown olarak biçimlendirilir: kalın, italik, listeler, renkli kod blokları. HTML yanıtlar da tarayıcıdaki gibi gösterilir.",
        "Replies are rendered as Markdown, including bold, italics, lists, and syntax-highlighted code. HTML replies are also rendered.",
        "Răspunsurile sunt formatate ca Markdown, inclusiv aldine, cursive, liste și cod evidențiat. Răspunsurile HTML sunt, de asemenea, afișate.",
    ),
    (
        "Yerel Ollama modeli",
        "Local Ollama model",
        "Model Ollama local",
    ),
    (
        "Ollama hatası: HTTP {status}",
        "Ollama error: HTTP {status}",
        "Eroare Ollama: HTTP {status}",
    ),
    (
        "{path} içinde .onnx sesi bulunamadı. Piper ses dosyalarını bu klasöre koyun.",
        "No .onnx voice found in {path}. Put Piper voice files in this folder.",
        "Nu s-a găsit nicio voce .onnx în {path}. Puneți fișierele Piper în acest folder.",
    ),
    (
        "{count} ses bulundu.",
        "Found {count} voices.",
        "S-au găsit {count} voci.",
    ),
    (
        "{messages} mesaj · Konuş {characters} karakter",
        "{messages} messages · Speak {characters} characters",
        "{messages} mesaje · Vorbește {characters} caractere",
    ),
    ("Bağlı", "Connected", "Conectat"),
    ("Hazırlanıyor…", "Preparing…", "Se pregătește…"),
    (
        "“{title}” dosyası silinecek. Kaydedilmemiş değişiklikler kaybolur. Emin misiniz?",
        "The file “{title}” will be deleted. Unsaved changes will be lost. Are you sure?",
        "Fișierul „{title}” va fi șters. Modificările nesalvate se vor pierde. Continuați?",
    ),
    ("Menü", "Menu", "Meniu"),
    (
        "Ayarlar klasörü oluşturulamadı: {error}",
        "Could not create the settings folder: {error}",
        "Nu s-a putut crea folderul setărilor: {error}",
    ),
    (
        "Ayarlar serileştirilemedi: {error}",
        "Could not serialize settings: {error}",
        "Nu s-au putut serializa setările: {error}",
    ),
    (
        "Ayarlar yazılamadı: {error}",
        "Could not write settings: {error}",
        "Nu s-au putut scrie setările: {error}",
    ),
    (
        "Konuş panelinde metni yazın veya panodan yapıştırın; seçili ses klasöründeki bir .onnx sesi seçip Konuş düğmesine basın. WAV olarak kaydet düğmesi aynı metni 16-bit mono WAV dosyasına yazar. Panel sağdaki tutamakla veya Menü'den gizlenip açılabilir.",
        "Type or paste text in the Speak panel, choose an .onnx voice from the selected voice folder, and press Speak. Save as WAV writes the same text to a 16-bit mono WAV file. The panel can be shown or hidden using the handle on the right or the Menu.",
        "Tastați sau lipiți text în panoul Vorbește, alegeți o voce .onnx din folderul selectat și apăsați Vorbește. Salvează ca WAV scrie același text într-un fișier WAV mono pe 16 biți. Panoul poate fi afișat sau ascuns cu ajutorul mânerului din dreapta sau din Meniu.",
    ),
    (
        "Koyu temaya geç",
        "Switch to dark theme",
        "Treci la tema întunecată",
    ),
    (
        "Kurulu model bulunamadı",
        "No installed model found",
        "Nu a fost găsit niciun model instalat",
    ),
    (
        "Markdown notu aç",
        "Open Markdown note",
        "Deschide nota Markdown",
    ),
    (
        "Metin panoya kopyalanamadı: {error}",
        "Could not copy text to clipboard: {error}",
        "Nu s-a putut copia textul în clipboard: {error}",
    ),
    (
        "Okunacak metin boş.",
        "There is no text to read.",
        "Nu există text de citit.",
    ),
    (
        "Piper TTS ve yerel Ollama modelleriyle çalışan masaüstü uygulaması.",
        "A desktop application powered by Piper TTS and local Ollama models.",
        "O aplicație desktop bazată pe Piper TTS și modele Ollama locale.",
    ),
    (
        "Rumence: ă â î ș ț",
        "Romanian: ă â î ș ț",
        "Română: ă â î ș ț",
    ),
    ("Satır içi kod", "Inline code", "Cod în linie"),
    (
        "Ses modelleri: huggingface.co/rhasspy/piper-voices (Rumence için ro_RO seslerini indirin).",
        "Voice models: huggingface.co/rhasspy/piper-voices (download ro_RO voices for Romanian).",
        "Modele vocale: huggingface.co/rhasspy/piper-voices (descărcați vocile ro_RO pentru română).",
    ),
    ("Tablo", "Table", "Tabel"),
    (
        "\"{title}\" dosyası silinecek. Kaydedilmemiş değişiklikler kaybolur. Emin misiniz?",
        "The file \"{title}\" will be deleted. Unsaved changes will be lost. Are you sure?",
        "Fișierul „{title}” va fi șters. Modificările nesalvate se vor pierde. Continuați?",
    ),
    ("kod", "code", "cod"),
    ("metin", "text", "text"),
    ("not", "note", "notiță"),
    (
        "yerel AI · Piper TTS",
        "Local AI · Piper TTS",
        "AI local · Piper TTS",
    ),
    ("İtalik", "Italic", "Cursiv"),
    ("Metin temizlendi.", "Text cleared.", "Textul a fost șters."),
];

pub fn tr(language: Language, source: &str) -> &str {
    if language == Language::Turkish {
        return source;
    }
    let Some((_, english, romanian)) = TRANSLATIONS
        .iter()
        .find(|(turkish, _, _)| *turkish == source)
    else {
        return source;
    };
    match language {
        Language::Turkish => source,
        Language::English => english,
        Language::Romanian => romanian,
    }
}

pub fn format(language: Language, source: &str, values: &[(&str, &str)]) -> String {
    let mut rendered = tr(language, source).to_string();
    for (name, value) in values {
        rendered = rendered.replace(&format!("{{{name}}}"), value);
    }
    rendered
}

#[cfg(test)]
mod tests {
    use super::{Language, TRANSLATIONS, default_system_prompt, format, tr};
    use serde::{Deserialize, Serialize};
    use std::collections::HashSet;

    #[test]
    fn language_enum_uses_stable_snake_case_values() {
        #[derive(Serialize, Deserialize)]
        struct Config {
            language: Language,
        }

        assert_eq!(
            toml::to_string(&Config {
                language: Language::English,
            })
            .unwrap(),
            "language = \"english\"\n"
        );
        assert_eq!(
            toml::from_str::<Config>("language = \"romanian\"")
                .unwrap()
                .language,
            Language::Romanian
        );
        assert_eq!(Language::default(), Language::English);
    }

    #[test]
    fn translates_and_formats_representative_ui_text() {
        let source = "Aşağıya bir mesaj yazın; yanıt “{model}” modelinden akış olarak gelir.";
        assert_eq!(
            format(Language::English, source, &[("model", "llama3")]),
            "Enter a message below to get a streamed response from “llama3”."
        );
        assert_eq!(
            format(Language::Romanian, source, &[("model", "llama3")]),
            "Scrieți un mesaj mai jos pentru a primi un răspuns în flux de la modelul „llama3”."
        );
        assert_eq!(tr(Language::Turkish, "Not Defteri"), "Not Defteri");
        assert_eq!(tr(Language::English, "Menü"), "Menu");
        assert_eq!(tr(Language::Romanian, "Menü"), "Meniu");
        assert_eq!(tr(Language::Romanian, "Arayüz dili"), "Limba interfeței");
        assert_eq!(tr(Language::Romanian, "Ayarlar"), "Setări");
        assert_eq!(
            default_system_prompt(Language::English),
            "Write replies in English. Use Markdown syntax. Show Romanian text in blue. Do not include pronunciation guides."
        );
    }

    #[test]
    fn translation_source_keys_are_unique() {
        let mut keys = HashSet::new();
        assert!(
            TRANSLATIONS
                .iter()
                .all(|(source, _, _)| keys.insert(*source))
        );
    }
}
