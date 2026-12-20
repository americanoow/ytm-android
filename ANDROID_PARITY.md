# Android: o que falta para a paridade máxima

A primeira versão Android é o núcleo: interface, login, busca, biblioteca, reprodução
(também com a tela apagada) e notificação de mídia. Esta é a lista do que o desktop tem
e o Android ainda não, com um caminho sugerido para cada item. Ordem dentro de cada
bloco: do mais útil para o menos.

## Uso no celular

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Layout para tela estreita | Celular: barra inferior, mini player, player próprio com painéis inferiores, páginas e Ajustes empilhados. Tablet: a barra lateral recolhida e tamanhos de toque (`src/ui/form.rs`, `src/ui/mobile/`) | Player próprio para tablet; Transferir (depois do login) e diálogos revisados no aparelho; celular deitado com barras mais baixas |
| Toque | Toque longo abre menus como painéis inferiores; alvos de 48 dp; arrastar fecha o player e os painéis | Alvos ainda pequenos: nomes de artista dentro de textos e os corações da barra do player no tablet |
| Teclado virtual | Texto simples via uma `View` própria (`MainActivity.KeyboardView`) | Copiar, colar, seleção e composição completa: migrar para GameActivity + GameTextInput |
| Botão voltar | Fecha menu, painel, player, busca e volta páginas; na primeira tela vai para segundo plano | Gesto preditivo |
| Área de transferência e links | Verificar no aparelho; links podem não abrir | Abrir URLs com `Intent.ACTION_VIEW` via JNI |
| Leitor de tela | Desligado (`accesskit` exige GameActivity) | Vem junto com a migração para GameActivity |

## Conta

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Login | A página do Google numa `WebView`, onde se digita a conta e a senha | Entrar sem digitar a senha (linha abaixo) |
| Conta do aparelho sem senha | O token OAuth é recusado (`UNREGISTERED_ON_API_CONSOLE`) e o endereço de sessão web (`weblogin`) ainda leva à página de senha do Google. O app **não** imita a assinatura do YouTube Music | Só com um caminho que o Google ou o microG aceitem para este app |
| Guarda dos cookies | Arquivo na pasta privada do app (`vault.rs`) | Cifrar com uma chave do Android Keystore |
| Login do Spotify (transferência) | A página do próprio Spotify numa WebView | Conferir no aparelho, inclusive o login com Google, Facebook ou Apple |

## Reprodução

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Segundo plano | Serviço em primeiro plano; a lógica roda sem janela (patch em `vendor/eframe`) | Mover a fila para fora da interface, para não depender do laço do eframe. Testar com a economia de bateria da Samsung |
| Fallback do yt-dlp | Não existe no Android (nem o Node baixado por `node.rs`) | Embutir yt-dlp via Chaquopy, ou depender só dos clientes InnerTube + QuickJS |
| Verificação das letras (Turnstile) | A página da própria API numa WebView (`LyricsCheck.java`), visível só se a Cloudflare pedir um toque | Conferida num Galaxy A55 |
| Saída de áudio | A do sistema | `MediaRouter` para escolher a saída |
| Equalizador do sistema | Só o equalizador do app | Anunciar a sessão de áudio (`ACTION_OPEN_AUDIO_EFFECT_CONTROL_SESSION`) para o SoundAlive |
| Vídeos | Decodificados na CPU (openh264) | `MediaCodec`, que gasta bem menos bateria |
| Sem rede no Wi-Fi com a tela apagada | A verificar | `WifiLock` ou migrar o player para Media3 |

## Integrações

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Chromecast | `Channel::open` falha no Android | Usar rustls aceitando o certificado do aparelho, ou o Cast SDK; a busca mDNS precisa de `MulticastLock` |
| AirPlay | Compila, não testado | `MulticastLock` para a descoberta |
| Android Auto, widget | Não há | `MediaBrowserService` (ou Media3 `MediaLibraryService`) e um `AppWidgetProvider` |
| Reconhecer música | Ouve pelo microfone (pede a permissão no primeiro uso) | `AudioPlaybackCapture`, para ouvir o que o próprio celular toca |
| Last.fm, ListenBrainz, Jam | Compilam, não testados | Testar; Jam precisa de um filtro de intent para `ytm-rs://` |
| Discord | Não há IPC no Android | Sem equivalente |
| Notificação "tocando agora" opcional, atalhos globais, bandeja, iniciar com o sistema | Os ajustes ainda aparecem, sem efeito | Esconder em `ui/integrations.rs` e `ui/hotkeys.rs`; botões de fone já funcionam pela `MediaSession` |

## Arquivos

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Downloads | Na pasta privada do app; somem ao desinstalar | `MediaStore` (pasta Música) |
| Escolher pasta, enviar músicas | Avisam que não há seletor de arquivos (a capa de playlist já usa o seletor de fotos) | Storage Access Framework (`ACTION_OPEN_DOCUMENT`) |
| Temas e fontes importados | Sem seletor | O mesmo SAF |

## Distribuição

| Item | Hoje | Caminho sugerido |
| --- | --- | --- |
| Atualizações | Verifica os releases do GitHub (`americanoow/ytm-android`), baixa o APK com verificação SHA-256 e instala via `PackageInstaller` | F-Droid/Obtainium opcional |
| Assinatura | Chave de depuração, salvo secrets no CI | Gerar uma chave própria e cadastrar os secrets descritos em `.github/workflows/android.yml` |
| Ícone | O PNG do desktop | Ícone adaptativo e monocromático |
| ABIs | arm64-v8a (e x86_64 para emulador) | armeabi-v7a só se houver aparelho antigo |
| Tradução | Textos `android-*` só em `en-US` | Traduzir em `locales/pt-BR/window.ftl` e demais |
