# NitroTerm Ultra Lite 0.4.2

As instruções de compilação abaixo valem para a branch principal. Os pacotes de versões anteriores podem conter auxiliares antigos.

## Renderização adaptativa em v0.4.2

O terminal copia apenas a faixa de linhas modificadas durante a edição normal. Restaura a superfície ao reexibir a janela e agrupa eventos consecutivos de redimensionamento.

## Janela principal

Ctrl+Shift+T abre uma aba na janela atual. Ctrl+PageUp e Ctrl+PageDown alternam as sessões. Ctrl+Shift+W fecha a aba ativa. As barras superiores identificam as abas, com a atual em verde. Até oito sessões independentes. O consumo das aplicações e shells iniciados em cada aba é adicional. As fontes X11 do terminal nativo têm cobertura limitada. O lançador nitroterm-tabs permanece para compatibilidade com Unicode via VTE.

Os executáveis desta versão incluem os atalhos descritos acima.


## Auxiliar em Rust

Modo GTK3/VTE opcional. Requer GTK 3 e libvte-2.91.so.0. Ctrl+Shift+T abre uma aba e Ctrl+Shift+W fecha a atual. Ctrl+PageUp e Ctrl+PageDown alternam abas. Ctrl+Shift+C e Ctrl+Shift+V usam a área de transferência. Aceita `-w diretório` e `-e comando argumentos`. Para menor consumo, use o executável padrão.

Depois de instalar o programa principal, execute na raiz do repositório:

```sh
rustc --edition=2021 -O -C strip=symbols -L "$HOME/.local/lib/nitro-extras/usr/lib/x86_64-linux-gnu" tabs.rs -o nitroterm-vte
install -Dm755 nitroterm-vte "$HOME/.local/bin/nitroterm-vte"
install -Dm755 nitroterm-tabs "$HOME/.local/bin/nitroterm-tabs"
```


Terminal experimental em Rust `no_std` para Linux x86-64. Requer X11 ou XWayland local de 24 bits, fontes X11 `9x15` e `9x15bold` e suporte a `TIOCGPTPEER`.

## Instalação

Baixe o [pacote Linux e o SHA-256](https://github.com/FelipeSeiji/nitroterm-ultra-lite/releases/tag/v0.4.2) na mesma pasta e execute sem sudo.

```sh
sha256sum -c NitroTerm-0.4.2-linux-x86_64.tar.gz.sha256 &&
tar -xzf NitroTerm-0.4.2-linux-x86_64.tar.gz &&
cd nitroterm-0.4.2 &&
./instalar.sh
```

Para abrir sem instalar, execute `./nitroterm` na pasta extraída. Para compilar o código deste repositório, use `./build.sh` com rustc 1.85.1, GCC e GNU ld.

## Uso

Arraste para selecionar e use Ctrl+Shift+C para copiar. Ctrl+Shift+V cola até 8 KiB e troca quebras de linha por espaços. Use Shift+Page Up e Shift+Page Down para navegar pelas 412 linhas do histórico.

A compatibilidade com XTerm é parcial. A fonte exibe Latin-1, sem emojis ou composição por teclas mortas. A janela aceita até 160 colunas e 100 linhas.
