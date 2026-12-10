<p align="center">
  <img src="assets/icon.png" width="112" alt="Ícone do Xpad Tester">
</p>

<h1 align="center">Xpad Tester</h1>

<p align="center">
  Testador visual de controles Xbox para Windows: botões, analógicos, gatilhos, vibração e <b>diagnóstico de drift</b>.<br>
  Um único <code>.exe</code> de ~5 MB, feito em Rust.
</p>

<p align="center">
  <a href="https://github.com/TTreter/xpad-tester/releases/latest"><img src="https://img.shields.io/github/v/release/TTreter/xpad-tester?label=download&color=48cd7d" alt="Download"></a>
  <img src="https://img.shields.io/badge/plataforma-Windows%2010%20%7C%2011-0078d4" alt="Windows 10 e 11">
  <img src="https://img.shields.io/badge/feito%20em-Rust-b7410e" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue" alt="Licença MIT"></a>
</p>

![Tela principal do Xpad Tester](docs/screenshot.png)

## Por que existe

Seu personagem anda sozinho? A câmera gira devagar sem você tocar em nada? Isso é **drift**: o analógico não volta ao centro. O Xpad Tester mostra, em números e de forma visual, o quanto cada analógico se afasta do centro em repouso, e diz se uma zona morta resolve ou se é hora de limpar ou trocar o módulo.

Ele também testa todo o resto do controle: cada botão, o curso dos gatilhos, a circularidade dos analógicos e os quatro motores de vibração.

## Recursos

**Visualização ao vivo**
- Desenho do controle no formato Xbox One, com cada botão acendendo ao ser pressionado e os analógicos se movendo de forma suave.
- Radar de precisão de cada analógico: posição bruta, rastro, zona morta padrão, alcance máximo por ângulo e os pontos onde o stick parou ao ser solto. Tem zoom de 4x para enxergar desvios pequenos.
- Gatilhos vistos de perfil, girando conforme o curso, com a marca do máximo atingido.
- Osciloscópio dos eixos e gatilhos ao longo do tempo, com valores brutos e sem suavização.

**Diagnóstico**
- **Teste de drift em repouso**: 3 s de preparo e 5 s de gravação, reamostrada a cada 5 ms. Mostra desvio médio, desvio máximo, direção, ruído e a zona morta sugerida, numa régua colorida.
- **Retorno ao centro**: empurre o stick até a borda e solte. O app registra onde ele parou e mede a dispersão, o que revela mola ou potenciômetro gastos.
- **Circularidade**: gire o stick encostado na borda para medir o erro médio em relação ao círculo.
- **Chatter**: detecta cliques duplos em menos de 25 ms, sinal de contato gasto.
- **Card "Saúde do controle"**: resumo de tudo, sempre visível.

**Botões, vibração e relatório**
- Grade de teclas que fica verde conforme você testa, com contador de cliques e tempo pressionado.
- Vibração nos **4 motores** (grave, agudo e os dois dos gatilhos), com testes automáticos: cada motor, pulsos e rampa.
- Informações do dispositivo: nome, VID:PID, conexão, bateria em %, taxa de leitura.
- Relatório em Markdown com observações automáticas, para copiar ou salvar.

<p align="center">
  <img src="docs/diagnostico.png" width="400" alt="Aba Diagnóstico com a régua de drift">
  &nbsp;&nbsp;
  <img src="docs/botoes.png" width="400" alt="Aba Botões com a grade de teclas">
</p>

## Download

Baixe o `xpad-tester.exe` na página de [**Releases**](https://github.com/TTreter/xpad-tester/releases/latest) e execute. Não precisa instalar nada.

Requisitos:
- Windows 10 ou 11, 64 bits.
- Controle Xbox One, Xbox Series X|S ou compatível com XInput, ligado por USB, Bluetooth ou adaptador sem fio.

> Como o executável não é assinado digitalmente, o Windows SmartScreen pode avisar na primeira execução. Clique em **Mais informações → Executar assim mesmo**.

## Como testar drift

1. Conecte o controle e abra o app. O desenho deve reagir aos botões.
2. Vá na aba **Diagnóstico** e clique em **Iniciar teste**.
3. Apoie o controle na mesa e não toque nele por 8 segundos.
4. Leia o resultado:

| Desvio máximo em repouso | Veredito | O que significa |
|---|---|---|
| até 6% | **Bom** | Normal para um controle saudável. |
| 6% a 15% | **Atenção** | Aparece em jogos com zona morta pequena. A zona morta sugerida resolve. |
| acima de 15% | **Drift provável** | Tende a aparecer na maioria dos jogos. Limpeza ou troca do módulo do analógico. |

5. Para completar o diagnóstico, empurre cada analógico até a borda e solte, várias vezes, em direções diferentes. Se os pontos laranja no radar caírem espalhados longe do centro, o retorno ao centro está irregular.

Faça o teste mais de uma vez: num controle com drift, o centro costuma mudar de lugar a cada vez que o stick para.

## Compilar a partir do código

Requer o [Rust](https://rustup.rs) com o toolchain **MSVC** e as Visual Studio Build Tools (componente "Desenvolvimento para desktop com C++"). O arquivo `rust-toolchain.toml` já seleciona o toolchain certo.

```powershell
git clone https://github.com/TTreter/xpad-tester.git
cd xpad-tester
cargo build --release
.\target\release\xpad-tester.exe
```

O ícone é gerado por um script Python (requer o [Pillow](https://pypi.org/project/pillow/)), caso você queira alterá-lo:

```powershell
python assets/make_icon.py
```

## Estrutura do projeto

```
xpad-tester/
├── assets/            ícone (.ico, .png, .rgba) e o script que o gera
├── docs/              capturas de tela do README
├── build.rs           embute o ícone e os metadados no .exe
└── src/
    ├── main.rs        janela e ponto de entrada
    ├── input/         leitura do controle
    │   ├── poller.rs  thread de leitura (~1 kHz)
    │   ├── xinput.rs  XInput carregado dinamicamente (inclui o botão Guide)
    │   └── wgi.rs     Windows.Gaming.Input (bateria, VID/PID, 4 motores)
    ├── analysis/      estatísticas contínuas e teste de drift
    ├── app/           interface: área central, painel lateral, saúde, vibração
    ├── ui/            desenhos e widgets (controle, radar, gatilhos, osciloscópio)
    └── report.rs      relatório em Markdown
```

## Como funciona por dentro

- Uma thread dedicada lê o controle pelo **XInput** em cerca de 1 kHz. Ela usa a função não documentada `XInputGetStateEx`, que também entrega o botão Guide.
- O histórico guarda só as **mudanças de estado**, usando o número de pacote do XInput. Por isso o teste de drift reamostra o histórico em intervalos fixos de 5 ms: assim cada instante tem o mesmo peso, mesmo que o stick fique parado sem gerar leituras novas.
- O **Windows.Gaming.Input** complementa o XInput com nome, VID:PID, bateria em % e os motores dos gatilhos, que o XInput não expõe.
- A interface usa [egui](https://github.com/emilk/egui) com renderização OpenGL. O controle é desenhado em vetor: o contorno é feito de curvas de Bézier, triangulado por *ear clipping* e pintado com degradê por vértice.
- A suavização existe só na animação. Todos os números e testes usam os valores brutos, porque suavizar esconderia justamente o drift.

## Limitações

- **Botão Share** (controles Series X|S): nem o XInput nem o Windows.Gaming.Input dão acesso a ele.
- **Vibração**: o app só envia o comando; não há como ler se o motor girou. Confirme pelo tato e pelo som. Pelo Windows.Gaming.Input, a vibração costuma exigir a janela em foco.
- **Vários controles ao mesmo tempo**: a associação entre o slot do XInput e o controle no Windows.Gaming.Input segue a ordem de conexão e pode errar. Isso afeta só os motores dos gatilhos, a bateria em % e o nome.
- Não é possível ler a versão do firmware nem medir a latência real sem hardware externo.
- Apenas Windows.

## Licença

[MIT](LICENSE) © 2026 Tiago Treter
