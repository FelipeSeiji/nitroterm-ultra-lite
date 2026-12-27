# NitroTerm Ultra Lite 0.4.0

Terminal experimental em Rust `no_std` para Linux x86-64. Requer X11 ou XWayland local de 24 bits, fontes X11 `9x15` e `9x15bold` e suporte a `TIOCGPTPEER`.

## Instalação

Baixe o [pacote Linux e o SHA-256](https://github.com/FelipeSeiji/nitroterm-ultra-lite/releases/tag/v0.4.0) na mesma pasta e execute sem sudo.

```sh
sha256sum -c NitroTerm-0.4.0-linux-x86_64.tar.gz.sha256 &&
tar -xzf NitroTerm-0.4.0-linux-x86_64.tar.gz &&
cd nitroterm-0.4.0 &&
./instalar.sh
```

Para abrir sem instalar, execute `./nitroterm` na pasta extraída. Para compilar o código deste repositório, use `./build.sh` com rustc 1.85.1, GCC e GNU ld.

## Uso

Arraste para selecionar e use Ctrl+Shift+C para copiar. Ctrl+Shift+V cola até 8 KiB e troca quebras de linha por espaços. Use Shift+Page Up e Shift+Page Down para navegar pelas 412 linhas do histórico.

A compatibilidade com XTerm é parcial. A fonte exibe Latin-1, sem emojis ou composição por teclas mortas. A janela aceita até 160 colunas e 100 linhas.
