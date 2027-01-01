// SPDX-License-Identifier: GPL-3.0-or-later
// This fork's own Portuguese for what SUSPECT NATIVE's options do, over that of native-words.js: there a whole language is
// one line, and every change of the original's would be a conflict. An option that is not here keeps the original's words.
'use strict';
(() => {
  const { labels, text } = window.NATIVE_WORDS.pt;
  const does = {
    pc_controls: 'Quem cuida deles no jogo. Se você usa outro programa ou mod, escolha “Outro programa ou mod” e o Suspect não interfere.',
    resolution: 'Tamanho de saída do jogo.',
    display_mode: 'Janela ou tela cheia sem bordas, que muda na hora. No jogo, Alt+Enter também alterna.',
    frame_rate: 'Quadros por segundo que o jogo tenta atingir.',
    sync_interval: 'Cada quadro fica na tela por este número de atualizações (VSync). Sem escolha, ele é mostrado assim que fica pronto.',
    tearing: 'Ligado (padrão), mostra os quadros assim que ficam prontos, sem tearing com G-Sync ou FreeSync. Desligado, espera a atualização da tela. Vale na próxima inicialização.',
    hdr: 'HDR10 nativo, que precisa do HDR do Windows ligado.',
    hdr_paper_white: 'Com HDR, o brilho dos menus, do HUD e das partes brancas, em nits (padrão: 150). Aumente se a imagem estiver escura e diminua se o branco incomodar. Muda na hora.',
    hdr_max_nits: 'Com HDR, o brilho máximo da sua tela, em nits. Auto lê o valor da tela, mas defina à mão se as partes claras estourarem ou parecerem apagadas. Precisa reiniciar o jogo.',
    upscaler: 'NVIDIA DLSS ou AMD FSR (FSR 4 se a placa tiver, senão FSR 3.1), no lugar do upscaler do jogo.',
    ray_reconstruction: 'Usa o DLSS Ray Reconstruction para limpar reflexos e iluminação de ray tracing, e precisa de uma RTX com DLSS e ray tracing ligados. Custa muito FPS nas RTX 20 e 30, principalmente em 4K, e bem menos nas RTX 40 e 50. Vem desligado e precisa reiniciar.',
    rr_raw: 'Manda ao Ray Reconstruction os raios de reflexo de um quadro sem suavizar, ao custo de FPS. Só funciona com o Ray Reconstruction ligado e na versão nativa. Vem desligado e vale na próxima inicialização, que demora alguns segundos a mais uma vez.',
    rr_preset: 'O modelo do Ray Reconstruction a partir da próxima inicialização: automático (a NVIDIA escolhe) ou os presets transformer D ou E.',
    dlss_preset: 'O modelo do DLSS (K, J, M ou L), que precisa de um arquivo DLSS recente.',
    frame_generation: 'Coloca de um a cinco quadros gerados para cada quadro do jogo (2x a 6x; o FSR gera um), com upscaling DLSS ou FSR.',
    frame_generator: 'NVIDIA DLSS ou AMD FSR, e os dois funcionam com qualquer upscaler.',
    stay_under_screen: 'Segura o jogo para que os quadros finais, com os gerados, fiquem logo abaixo da taxa da tela. Use se a imagem rasgar com a geração de quadros ligada. Não baixa de 30 quadros reais e, se ainda for demais, diminua a geração de quadros. Muda na hora.',
    reflex: 'Começa cada quadro o mais tarde possível para reduzir a latência. O Boost segura o clock no máximo (NVIDIA).',
    frame_warp: 'Gira cada quadro um pouco para onde o mouse ou o analógico está mirando, e o giro aparece um quadro antes. Precisa de uma RTX, do DLSS e do nvngx_latewarp.dll da NVIDIA (sua cópia, em dlss\\ ao lado do suspect-native.exe ou na pasta de modelos do DLSS). Funciona com a geração de quadros DLSS, não com FSR, MVFG, DittoSR ou Streamline. As bordas descobertas pelo giro mostram um reflexo da borda da imagem.',
    frame_warp_reach: 'O máximo que o Frame Warp gira a imagem. Até 1,9° fica limpo, e acima disso acompanha melhor giros rápidos, mas pode deixar buracos e granulação nas bordas dos objetos.',
    texture_detail: 'Texturas 1 ou 2 níveis menos detalhadas. Cada nível corta cerca de 75% da VRAM das texturas próximas (veja no F9).',
    sharper_textures: 'Carrega as texturas para o tamanho da sua tela, e não para a imagem menor de que o DLSS ou o FSR parte, também acima de 100 km/h. Serve para texturas borradas em um modo baixo do upscaler ou dirigindo rápido, mas usa mais memória de vídeo, então deixe desligado se a sua estiver quase cheia. Muda na hora.',
    mip_bias: 'Nível de textura que o jogo lê: abaixo de 0 é mais nítido e cintila mais, acima de 0 é mais suave. Auto (DLSS) segue o valor da NVIDIA para a escala de renderização, Auto suave usa a metade e Desligado mantém o do jogo.',
    aniso: 'Nitidez das texturas vistas em ângulo (ruas, adesivos, pisos). Desligado mantém a do jogo; de 2x a 16x define o mínimo. Em 16x custa um pouco de GPU.',
    draw_distance: 'Até onde objetos e grama mantêm o detalhe, em porcentagem do valor do jogo (20% a 150%). Abaixo de 100%, objetos pequenos somem mais cedo e a CPU trabalha menos. Muda junto a distância de detalhe de objetos, a da grama e o descarte de objetos pequenos, menos o que você ajustou à mão.',
    reflection_quality: 'Mais alto fica mais limpo; mais baixo dá mais FPS.',
    ray_tracing: 'Luz, sombras e reflexos do jogo. Hardware usa os núcleos de ray tracing da placa, e Software, nesta versão, é igual. Desligado serve para placas mais fracas, com luz, reflexos e espelhos estimados. Vale na próxima inicialização.',
    scaling_mode: 'Tamanho em que o jogo renderiza, em relação à saída. Menor é mais rápido e menos nítido. Com DLSS ou FSR, quem define é o modo do upscaler.',
    exposure: 'Clareia ou escurece a imagem na hora, sem mexer na interface (-2 a +2 EV, e +1 é o dobro da luz).',
    color_temperature: 'Deixa a imagem mais fria (abaixo de 0%) ou mais quente (acima) na hora, sem mexer na interface. Em 0% fica a cor do jogo.',
    aim_vignette: 'Desligado, tira a vinheta ao mirar ou andar rápido. Só funciona com a versão compatível do jogo.',
    lens_flare: 'Desligado, tira o reflexo de lente. Só funciona com a versão compatível do jogo.',
    heat_haze: 'Desligado, tira o tremor do ar quente sobre ruas, fogo e escapamentos, sem mudar o céu nem a atmosfera. Vale na próxima inicialização, que traduz os shaders de novo uma vez.',
    weather: 'Jogo + chuva: o clima do jogo, com chuva nos momentos chuvosos. Variado: chuva, tempestades e neblina voltam se o clima travar; estações e capítulos da história não são seguidos. Só funciona com a versão compatível do jogo.',
    crowd_density: 'Pessoas nas ruas, em bancos e barracas, em porcentagem do valor do jogo (0% a 150%). Menos pessoas pesam menos na CPU, e a mudança vale para as que surgirem depois. Só funciona com a versão compatível do jogo.',
    traffic_density: 'Veículos rodando e estacionados, em porcentagem do valor do jogo (0% a 150%). Menos veículos pesam menos na CPU, e a mudança vale para os que surgirem depois. Só funciona com a versão compatível do jogo.',
    card_budget: 'O máximo de memória de vídeo que o jogo tenta usar. Menos deixa espaço para outros programas, mas as texturas podem carregar mais tarde. Auto segue o que o Windows dá à placa.',
    stream_budget: 'Memória para o streaming de texturas e geometria, no lugar da do console. Com 8 GB de memória de vídeo ou menos, deixe no padrão ou reduza: um número alto enche a placa.',
    nvapi_cvv: 'Usa a VRAM visível pela CPU, pela NVAPI, em placas NVIDIA com Resizable BAR sem o GPU_UPLOAD do D3D12 (RTX 20, ou RTX 30, 40 e 50 no Windows 10 ou antes do 24H2). Vem desligado e vale na próxima inicialização.',
  };
  for (const [key, words] of Object.entries(does)) if (labels[key]) labels[key] = [[labels[key]].flat()[0], words];
  Object.assign(text, {
    sub: 'As mesmas opções do menu F1, no jogo.',
    fgnone: 'Com esta versão do SUSPECT NATIVE, o {0} não gera quadros nesta placa. Escolha outro gerador ou atualize.',
    mvfg: 'O MVFG vem com o Native: de 2x a 6x em qualquer placa, sem baixar nada. É experimental: bordas e coisas finas podem borrar ou piscar.',
    resetq: 'Voltar todas as opções do SUSPECT NATIVE, de todas estas páginas, às do jogo? Uma cópia fica guardada, e dá para desfazer aqui. Só “NVAPI CPU-Visible VRAM” não muda.',
  });
})();
