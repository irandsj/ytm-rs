# Este fork

É o [ytm-rs](https://github.com/grapedjuice/ytm-rs) com a aba **Criar playlist**:
monta uma playlist a partir de um estilo, das suas palavras ou de músicas escolhidas
(com 5 parecidas a cada música), mostra a prévia e só salva na conta depois do "Criar".

- O ramo `fork` é uma versão do ytm-rs com os commits deste fork por cima.
- Todo dia o robô [Fork release](.github/workflows/fork-release.yml) olha se saiu
  versão nova do ytm-rs. Se saiu, põe os commits do fork por cima
  ([rebase.sh](.github/fork/rebase.sh)), roda os testes, faz o instalador do Windows e
  publica aqui com o mesmo número de versão.
- O app instalado procura atualização aqui (`src/update.rs`), então se atualiza
  sozinho como antes, já com a aba.
- Se os commits não encaixarem na versão nova, ou se os testes ou a compilação
  falharem, nada é publicado: o app continua na versão anterior e o robô abre uma
  issue. Aí é refazer o ramo `fork` em cima da versão nova e mandar de novo.
- Pra refazer uma versão: Actions → Fork release → Run workflow, com a tag (ex.: `v0.4.3`).

Diferença da versão oficial: a oficial vem com uma chave do Last.fm embutida; esta não.
