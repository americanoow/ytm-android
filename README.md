<div align="center">
  <img src="assets/icon/icon.png" alt="Ícone do ytm-rs" width="96">
  <h1>ytm-rs para Android</h1>
  <p><strong>YouTube Music em um app nativo e leve, no celular.</strong></p>
  <p>Escrito em Rust com egui. Sem Electron e sem o site rodando dentro do app.</p>
</div>

Este repositório é um **port para Android** do [ytm-rs](https://github.com/grapedjuice/ytm-rs), de [grapedjuice](https://github.com/grapedjuice), um cliente de YouTube Music para computador. O port é de **Juan Souza Couto** ([americanoow](https://github.com/americanoow)).

> Projeto não oficial. Não tem ligação com o Google nem com o YouTube.

## Alterações em relação ao original

Modificado a partir do ytm-rs 0.4.0, em dezembro de 2026, por Juan Souza Couto: interface para celular e tablet, integração com o Android (notificação, downloads em segundo plano, login, microfone, compartilhar), correções de toque e rolagem, e a remoção dos arquivos só de computador deste repositório. O histórico do Git mostra cada mudança. O código continua sob a [GPL-3.0](LICENSE), e os avisos de autoria do original são mantidos.

## Recursos

**Player**
- Capa, controles grandes e a linha da letra que está sendo cantada, pintando conforme a música
- Capas animadas nos álbuns que têm uma (ative em **Ajustes**)
- Deslizar o mini player troca de música; tocar no título abre o álbum, e no nome, o artista
- Salvar em playlist e compartilhar direto do player

**Letras**
- Várias fontes, sincronizadas por linha ou por palavra
- Duetos com um cantor de cada lado
- Tradução e romanização

**No Android**
- Toca em segundo plano, com controles na notificação, na tela de bloqueio e no fone
- Downloads continuam com o app minimizado
- Login pela página do próprio Google
- Reconhecimento de música pelo microfone (experimental)
- Foto de playlist escolhida na galeria
- Menus translúcidos, temas e vários ícones

O que ainda falta ou funciona diferente está em [ANDROID_PARITY.md](ANDROID_PARITY.md).

## Requisitos

- Android 11 ou mais novo
- Processador de 64 bits (arm64), como o de praticamente todo celular recente

Testado em um Samsung Galaxy A55.

## Instalação

1. Baixe o APK mais recente em [Releases](https://github.com/americanoow/ytm-android/releases).
2. Abra o arquivo no celular e permita instalar apps desse aplicativo.
3. Em aparelhos Samsung, se a instalação for recusada, desative o **Bloqueador automático** em *Ajustes › Segurança e privacidade*.

### Entrar na conta

Toque em **Entrar**: abre a página de login do Google, onde você digita a conta, a senha e a verificação em duas etapas. O app guarda a sessão na própria pasta privada. O Google pode recusar logins feitos dentro de um app a qualquer momento.

### Se o download ou a música parar com a tela apagada

Em *Ajustes do celular › Apps › ytm-rs › Bateria*, escolha **Sem restrições**.

## Compilar

Com JDK 17, Android SDK e NDK, Rust e `cargo-ndk`:

```sh
rustup target add aarch64-linux-android
cargo install cargo-ndk
bash android/build.sh
```

O APK sai em `android/app/build/outputs/apk/release/app-release.apk`. Os detalhes, inclusive para Windows, estão em [android/README.md](android/README.md).

Antes de contribuir, leia [CONTRIBUTING.md](CONTRIBUTING.md). Os testes rodam no computador:

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

## Privacidade

O app fala com o YouTube Music e, conforme o que você usa, com serviços de letras, tradução, capas animadas (Apple Music) e reconhecimento de música (Shazam). Veja [PRIVACY.md](PRIVACY.md).

## Créditos

- [ytm-rs](https://github.com/grapedjuice/ytm-rs), por grapedjuice: o aplicativo original, em que este port se baseia
- Todos que contribuíram com o projeto original: [lista de colaboradores](https://github.com/grapedjuice/ytm-rs/graphs/contributors)
- [egui](https://github.com/emilk/egui) na interface; [rodio](https://github.com/RustAudio/rodio) e Symphonia no áudio
- Busca e biblioteca vêm da própria API web do YouTube Music
- Os endereços de reprodução são decodificados com o [EJS](https://github.com/yt-dlp/ejs) do yt-dlp rodando em QuickJS
- Ouvir junto (Jam) usa um pequeno servidor do projeto original, feito com [workers-rs](https://github.com/cloudflare/workers-rs)
- O fundo animado se baseia no Kawarp, do [Better Lyrics](https://github.com/better-lyrics), e os temas foram adaptados da loja de temas dele, com crédito aos autores
- O reconhecimento de música usa código do [SongRec](https://github.com/marin-m/SongRec) (GPL-3.0)
- Fontes: Inter, DM Sans, Google Sans Flex, Figtree e Instrument Sans (SIL OFL 1.1). Ícones: Lucide

## Licença

[GPL-3.0](LICENSE), a mesma do projeto original.
