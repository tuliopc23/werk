import type { Dict } from './index';

export const pt: Dict = {
  htmlLang: 'pt-BR',
  meta: {
    home: [
      'Werk. Televisão de verdade em qualquer tela',
      'Um app de verdade para TV ao vivo, filmes, séries e esportes. Dolby Vision, Atmos, guia de canais e apps nativos para Apple, Android e Smart TVs.',
    ],
    features: [
      'Recursos do Werk: esportes, guia, legendas e mais',
      'Conheça cada detalhe do Werk: aba de esportes, ficha sobre o vídeo, modo sem spoiler, guia de canais, legendas duplas e pareamento por QR.',
    ],
    playback: [
      'Reprodução no Werk: Dolby Vision, Atmos e failover',
      'Reprodução de cinema e transmissão ao vivo sem engasgos: HDR10+, Dolby Vision, Atmos, TrueHD, 1080i para 60p e troca automática de sinal.',
    ],
    apps: [
      'Apps do Werk: Apple, Android, Smart TVs e Desktop',
      'Um mesmo app em todas as telas: iPhone, iPad, Mac, Apple TV, Android, Google TV, LG webOS, Samsung Tizen, Windows, Linux e Web.',
    ],
    roadmap: [
      'Roadmap do Werk: o que já existe e o que vem aí',
      'Acompanhe a evolução do Werk: apps nativos Apple e Android, Multiview, downloads offline, DVR companheiro, canais virtuais e busca inteligente.',
    ],
    connect: [
      'Conectar ao Werk: planos e configuração guiada',
      'Escolha o plano ideal, fale com a gente no WhatsApp e receba tudo pronto para abrir na TV, no celular ou no computador.',
    ],
    terms: ['Termos de uso | Werk', 'Termos de uso do Werk.'],
    privacy: [
      'Política de privacidade | Werk',
      'Como o Werk trata os seus dados.',
    ],
    notfound: ['Página não encontrada | Werk', 'Esta página não existe.'],
  },
  nav: {
    home: 'Início',
    features: 'Recursos',
    playback: 'Reprodução',
    apps: 'Apps',
    roadmap: 'Roadmap',
    connect: 'Conectar',
    cta: 'Começar',
    menu: 'Menu',
    lang: 'EN',
    themeToggle: 'Alternar tema claro e escuro',
    soundOn: 'Ativar som',
    skipIntro: 'Pular abertura',
    replayIntro: 'Rever abertura com som',
    swipeHint: 'Deslize para o lado para ver a tela inteira',
    terms: 'Termos de uso',
    privacy: 'Privacidade',
    legal: 'Legal',
    main: 'Navegação principal',
    footer: 'Rodapé',
  },
  hero: {
    title: ['Televisão de verdade.', 'Em qualquer tela.'],
    lead: 'O Werk transforma sua lista em um instrumento de imagem e som: esportes ao vivo, filmes com capa e nota, guia rápido e apps desenhados para cada tela.',
    facts:
      'Apple, Android, LG webOS, Samsung Tizen, macOS, Windows, Linux e Web',
    primary: 'Começar no WhatsApp',
    secondary: 'Explorar apps',
    altTv:
      'Tela inicial do Werk na TV com destaque principal e fila Continuar assistindo',
    altPhone: 'Werk no celular com acesso rápido aos jogos e biblioteca',
  },
  ecoBar: {
    label: 'Uma experiência. Todas as suas telas.',
    more: 'Ver todos os apps',
  },
  story: {
    label: 'Como o Werk funciona',
    skip: 'Pular para planos',
    chapters: [
      {
        id: 'esportes',
        shot: 'sports',
        layout: 'right',
        title: 'Esportes no centro da sala.',
        claim:
          'O jogo de hoje aparece pronto, com os canais certos e sem estragar o placar.',
        specs: [
          [
            'Hoje e ao vivo',
            'Partidas ordenadas por horário com o jogo principal no topo',
          ],
          [
            'Troca rápida',
            'Um toque alterna entre transmissões em HD, FHD ou 4K',
          ],
          [
            'Sem spoiler',
            'Oculte placares na tela, nos widgets e nas notificações',
          ],
        ],
      },
      {
        id: 'filmes',
        shot: 'film',
        layout: 'left',
        title: 'Cada filme com a página que merece.',
        claim:
          'Sinopse, elenco, classificação e escolha direta de qualidade e idioma.',
        specs: [
          [
            'Cinema em casa',
            'HDR10+, Dolby Vision e HLG quando o arquivo suporta',
          ],
          [
            'Áudio real',
            'Dolby Atmos, TrueHD e som espacial calibrados por dispositivo',
          ],
          [
            'Continuidade',
            'Retome exatamente do segundo onde parou em outra tela',
          ],
        ],
      },
      {
        id: 'tv',
        shot: 'live',
        layout: 'right',
        title: 'TV ao vivo que não trava no gol.',
        claim:
          'Grade de programação fluida e troca automática se uma fonte cair.',
        specs: [
          ['Guia 2D', 'Navegação suave no controle remoto e no toque'],
          [
            'Resgate rápido',
            'Mantém o último quadro enquanto reconecta ou troca o sinal',
          ],
          [
            'Canal anterior',
            'Volte ao último canal instantaneamente com um botão',
          ],
        ],
      },
      {
        id: 'player',
        shot: 'subtitles',
        layout: 'left',
        title: 'Apague a luz. O player some.',
        claim:
          'Pular abertura, legendas duplas, ajuste de sincronia e timer para dormir.',
        specs: [
          [
            'Legendas',
            'ASS estilizada, PGS, legenda dupla e brilho reduzido em HDR',
          ],
          [
            'Capítulos',
            'Pular abertura, recapitulação e próximo episódio automático',
          ],
          ['Timer', 'Volume reduz suave antes de pausar com opção de desfazer'],
        ],
      },
    ],
  },
  craft: {
    title: 'Feito para rodar liso.',
    lead: 'Detalhes de engenharia que você sente toda vez que aperta play.',
    cta: 'Ver página de reprodução',
    items: [
      {
        icon: 'lightning',
        title: 'Zapping sub-segundo',
        body: 'Pré-conexão inteligente ao destacar um canal no guia para abrir o vídeo quase no instante do clique.',
      },
      {
        icon: 'shield-check',
        title: 'Failover em 3 estágios',
        body: 'Erro imediato troca na hora. Travamento curto reconecta segurando o quadro. Queda real gira para o backup.',
      },
      {
        icon: 'qr-code',
        title: 'Pareamento por QR',
        body: 'Escaneie o código na TV com o celular, confirme o nome e entre sem digitar senha no controle remoto.',
      },
      {
        icon: 'eye-slash',
        title: 'Modo sem spoiler',
        body: 'Esconda placares e eventos no app, na tela de bloqueio, nos widgets e na barra superior do Mac.',
      },
    ],
  },
  compare: {
    title: 'Lista comum, ou Werk.',
    lead: 'A diferença aparece nos primeiros dez segundos de uso.',
    raw: 'App de lista comum',
    werk: 'Werk',
    rows: [
      {
        label: 'Visual',
        raw: 'Pastas secas e nomes cortados',
        werk: 'Capas, notas, elenco e tema claro ou escuro',
      },
      {
        label: 'Esportes',
        raw: 'Procurar canal por canal na mão',
        werk: 'Central de jogos com ficha sobre o vídeo e troca de sinal',
      },
      {
        label: 'Reprodução',
        raw: 'Player básico que engasga em 4K',
        werk: 'Dolby Vision, Atmos, legendas duplas e failover automático',
      },
      {
        label: 'Configuração',
        raw: 'Digitar links enormes na TV',
        werk: 'QR no celular com confirmação segura na tela',
      },
      {
        label: 'Telas',
        raw: 'Cada aparelho com um app diferente',
        werk: 'Mesma linguagem na Apple, Android, Smart TV e computador',
      },
    ],
  },
  roadmapPreview: {
    title: 'O que vem a seguir.',
    lead: 'Um plano claro: apps nativos para Apple e Android, Multiview e muito mais.',
    cta: 'Abrir roadmap completo',
  },
  plans: {
    title: 'Planos',
    lead: 'Dois caminhos para começar hoje.',
    note: 'Valores de exemplo. Os preços finais são confirmados no atendimento.',
    items: [
      {
        name: 'Canais 8K',
        tag: 'TV ao vivo e esportes',
        price: '00',
        per: 'R$ por mês',
        blurb:
          'Canais ao vivo em alta qualidade prontos para abrir no guia e na aba de esportes.',
        specs: [
          ['Canais', 'Ao vivo com guia e reserva automática'],
          ['Esportes', 'Aba dedicada com ficha da partida'],
          ['Telas', 'TV, celular e computador'],
        ],
        cta: 'Quero este plano',
      },
      {
        name: 'Biblioteca sob medida',
        tag: 'Filmes e séries',
        price: '00',
        per: 'R$ por mês',
        blurb:
          'Catálogo completo com capa, sinopse, notas e legendas ajustadas para a sua casa.',
        specs: [
          ['Qualidade', 'HDR, Dolby Vision e Atmos quando disponível'],
          ['Idiomas', 'Áudio e legenda na sua ordem preferida'],
          ['Instalação', 'Configuração guiada pela nossa equipe'],
        ],
        cta: 'Quero este plano',
      },
    ],
  },
  faq: {
    title: 'Dúvidas',
    items: [
      {
        q: 'Funciona em lista IPTV que eu já tenho?',
        a: 'Sim. O Werk lê sua lista e transforma tudo em uma biblioteca organizada com guia de canais, aba de esportes e um player muito mais estável.',
      },
      {
        q: 'Preciso digitar senha na Smart TV?',
        a: 'Não. Você abre a câmera do celular, lê o QR Code que aparece na TV e confirma o acesso com um toque.',
      },
      {
        q: 'E o app na App Store e Google Play?',
        a: 'Os apps nativos para iPhone, iPad, Mac, Apple TV, Android e Android TV estão em desenvolvimento avançado dentro da Fase 1. Hoje você já usa na Web, Desktop, Android (APK direto), LG webOS e Samsung Tizen.',
      },
      {
        q: 'Tem modo claro e escuro?',
        a: 'Sim. Tanto no app quanto neste site você alterna entre Carbono Escuro, Papel Claro ou automático pelo sistema.',
      },
      {
        q: 'Qual TV é compatível?',
        a: 'LG webOS (incluindo modelos 2020), Samsung Tizen (incluindo modelos 2020), Android TV, Google TV, NVIDIA Shield e Fire TV. No Apple TV, a versão nativa está na Fase 1.',
      },
    ],
  },
  final: {
    line: 'Pronto para ver a sua TV com outros olhos?',
    cta: 'Começar no WhatsApp',
    secondary: 'Ver apps e telas',
  },
  footer: {
    line: 'Um instrumento de imagem, som e esportes ao vivo para todas as suas telas.',
    product: 'Produto',
    platforms: 'Plataformas',
    legal: 'Legal',
    copyright: 'Todos os direitos reservados.',
  },
  features: {
    title: 'Tudo dentro do Werk.',
    lead: 'Um manual direto dos recursos que tornam o dia a dia mais rápido, bonito e confiável.',
    sections: [
      {
        id: 'esportes',
        title: 'Central de Esportes',
        lead: 'Seu time em primeiro lugar. O jogo de hoje com escalações, estatísticas, tabela e os melhores sinais prontos para abrir.',
        shot: 'sports',
        specs: [
          [
            'Ficha sobre o vídeo',
            'Abra lances, stats, escalações e tabela sem pausar a partida',
          ],
          [
            'Troca de sinal em 1 toque',
            'Alterne entre feeds por qualidade, idioma e saúde em tempo real',
          ],
          [
            'Cores acessíveis',
            'Contraste automático entre os dois clubes para leitura limpa',
          ],
          [
            'Modo sem spoiler',
            'Oculte placares no app, nos widgets e nas notificações ao vivo',
          ],
        ],
      },
      {
        id: 'catalogo',
        title: 'Filmes, séries e calendário',
        lead: 'Cada título com arte completa, elenco, nota, versões disponíveis e lembretes de estreia ao lado dos jogos do seu time.',
        shot: 'film',
        specs: [
          [
            'Retomar inteligente',
            'O botão diz exatamente o que toca: Continuar 41:20 ou T2 E5',
          ],
          [
            'Calendário unificado',
            'Estreias de séries, filmes e jogos em visão de mês ou agenda',
          ],
          [
            'Busca instantânea',
            'Localiza títulos, canais e times ignorando acentos',
          ],
        ],
      },
      {
        id: 'guia',
        title: 'TV ao vivo e guia 2D',
        lead: 'Grade pensada para o controle remoto, com favoritos no topo, canais mesclados e troca automática de sinal morto.',
        shot: 'live',
        specs: [
          [
            'Canais mesclados',
            'Fontes redundantes agrupadas em um único canal limpo',
          ],
          [
            'Atalhos rápidos',
            'Voltar ao canal anterior e mostrar o que passa agora',
          ],
          [
            'TVs antigas e novas',
            'Modo leve dedicado para rodar suave até em TVs 2020',
          ],
        ],
      },
      {
        id: 'legendas',
        title: 'Legendas, áudio e ajustes',
        lead: 'Controle total sobre idiomas, sincronia, estilo visual e tema do aplicativo em todas as telas.',
        shot: 'subtitles',
        specs: [
          [
            'Legenda dupla',
            'Dois idiomas na tela ao mesmo tempo para estudo ou conforto',
          ],
          [
            'Brilho calibrado',
            'Reduz o branco das legendas em HDR e Dolby Vision',
          ],
          [
            'Ajustes limpos',
            'Tudo agrupado em Assistir, Navegar, Visual e App',
          ],
        ],
      },
    ],
  },
  playback: {
    title: 'Imagem de cinema. Resposta ao vivo.',
    lead: 'Motores separados para filmes (fidelidade máxima) e TV ao vivo (troca instantânea e estabilidade).',
    vodTitle: 'Pipeline de cinema (VOD)',
    vodLead:
      'Aproveita cada recurso da sua tela e do seu sistema de som, do OLED 4K à barra Dolby Atmos.',
    vodSpecs: [
      [
        'HDR e Dolby Vision',
        'HDR10, HDR10+, HLG, Dolby Vision e AV1 10-bit com tone mapping preciso',
      ],
      [
        'Áudio espacial',
        'Dolby Atmos, áudio de objetos lossless (TrueHD e DTS:X em builds compatíveis) e modo noturno',
      ],
      [
        'Legendas avançadas',
        'ASS estilizada, PGS, legendas duplas e busca integrada de legendas',
      ],
      [
        'Capítulos e pré-carga',
        'Pular abertura e próximo episódio pré-carregado 30s antes dos créditos',
      ],
    ],
    liveTitle: 'Pipeline de TV ao vivo e esportes',
    liveLead:
      'Pensado para não travar no lance decisivo e trocar de sinal sem tela preta.',
    liveSpecs: [
      [
        'Desentrelaçamento',
        '1080i convertido para 50p/59.94p com nitidez em lances rápidos',
      ],
      [
        'Recuperação de atraso',
        'Acelera suavemente para alcançar a transmissão ao vivo se oscilar',
      ],
      [
        'Buffer adaptativo',
        'Abre rápido e estabiliza automaticamente em redes instáveis',
      ],
      [
        'Reconexão silenciosa',
        'Mantém o último quadro visível enquanto tenta reconectar',
      ],
    ],
    hudTitle: 'Telemetria para quem gosta de conferir',
    hudLead:
      'Pressione Info no controle ou toque no menu do player para abrir os dados reais em Diatype Mono.',
    hudToggleShow: 'Mostrar painel',
    hudToggleHide: 'Esconder painel',
    failoverTitle: 'Failover em 3 estágios',
    failoverLead:
      'Clique em cada estágio para ver como o Werk reage quando uma transmissão falha.',
    failoverStages: [
      {
        id: '0',
        label: 'Estágio 0 · 0ms',
        title: 'Erro fatal (403 / 404 / 5xx)',
        body: 'Sem espera e sem tela preta: pula imediatamente para a próxima fonte saudável da fila.',
        progress: '100%',
        color: 'var(--signal)',
      },
      {
        id: '1',
        label: 'Estágio 1 · 3s',
        title: 'Reconexão silenciosa',
        body: 'Congela o último quadro decodificado, acende um ponto âmbar discreto e reconecta em segundo plano.',
        progress: '55%',
        color: 'var(--warn)',
      },
      {
        id: '2',
        label: 'Estágio 2 · 6s',
        title: 'Rotação para backup',
        body: 'Se a fonte continuar parada, alterna para o backup e coloca o link com problema em pausa temporária.',
        progress: '82%',
        color: 'var(--ok)',
      },
    ],
  },
  apps: {
    title: 'Um app. Todas as suas telas.',
    lead: 'Feito para respeitar cada plataforma: Liquid Glass no ecossistema Apple, Material 3 no Android e performance máxima nas Smart TVs.',
    pairTitle: 'Conecte sua TV em segundos',
    pairLead:
      'O celular vira o controle de configuração. Escaneie o QR Code na TV, confirme o nome na tela e pronto.',
    pairSteps: [
      [
        'Abra o Werk na TV',
        'Aparece um código QR e um código curto de segurança na tela.',
      ],
      [
        'Escaneie pelo celular',
        'Faça login com segurança e escolha se quer levar tema e preferências.',
      ],
      [
        'Confirme e assista',
        'A TV mostra seu nome antes de entrar. Um toque e já está pronto.',
      ],
    ],
    groups: [
      {
        id: 'apple',
        name: 'Apple',
        status: 'App nativo em desenvolvimento (Fase 1)',
        statusTone: 'warn',
        summary:
          'iPhone, iPad, Mac e Apple TV construídos com SwiftUI nativo, Liquid Glass e integração profunda ao sistema.',
        marks: ['apple', 'tvos', 'macos'],
        badges: [
          {
            mark: 'app-store',
            sub: 'Em breve na',
            title: 'App Store',
            href: '/conectar',
          },
          {
            mark: 'testflight',
            sub: 'Fase 1',
            title: 'TestFlight',
            href: '/roadmap',
          },
        ],
        bullets: [
          'Interface com Liquid Glass flutuante sobre o vídeo sem atrapalhar a imagem',
          'Atividades ao vivo na tela bloqueada, Dynamic Island e barra de menu do Mac',
          'Siri, busca semântica no Spotlight e Apple TV Top Shelf',
          'Troca automática de HDR e taxa de quadros com suporte a QMS',
        ],
      },
      {
        id: 'android',
        name: 'Android e Android TV',
        status: 'APK direto disponível · Play Store na Fase 1',
        statusTone: 'ok',
        summary:
          'Celulares, tablets, dobráveis, Android TV, Google TV e NVIDIA Shield com Material 3 Expressive e motor duplo.',
        marks: ['android', 'android-tv', 'google-tv'],
        badges: [
          {
            mark: 'direct-apk',
            sub: 'Disponível agora',
            title: 'APK Direto',
            href: '/conectar',
          },
          {
            mark: 'google-play',
            sub: 'Em breve no',
            title: 'Google Play',
            href: '/roadmap',
          },
        ],
        bullets: [
          'Motor duplo nativo com troca automática para legendas ASS complexas e arquivos difíceis',
          'Canais Watch Next e controle por voz no Google TV',
          'Notificações ao vivo para partidas e Picture-in-Picture contínuo',
          'Layout adaptativo para celulares, dobráveis e tablets',
        ],
      },
      {
        id: 'tv',
        name: 'Smart TVs',
        status: 'Disponível agora',
        statusTone: 'ok',
        summary:
          'Pacotes dedicados para LG webOS, Samsung Tizen (incluindo modelos 2020) e Fire TV com modo leve de 60fps.',
        marks: ['webos', 'tizen', 'fire-tv'],
        badges: [
          {
            mark: 'webos',
            sub: 'Pacote .ipk',
            title: 'LG webOS',
            href: '/conectar',
          },
          {
            mark: 'tizen',
            sub: 'Pacote .wgt',
            title: 'Samsung Tizen',
            href: '/conectar',
          },
        ],
        bullets: [
          'Compatibilidade validada com TVs LG e Samsung a partir de 2020',
          'Reconciliação entre controle por setas e ponteiro Magic Remote na LG',
          'Atalhos físicos de canal, Info, modo sem spoiler e troca de sinal no controle',
          'Fire OS atendido pelo app Android; novos Fire TV via app Web',
        ],
      },
      {
        id: 'desktop',
        name: 'Desktop e Web',
        status: 'Disponível agora',
        statusTone: 'ok',
        summary:
          'App desktop para macOS, Windows e Linux com decodificação acelerada por hardware, mais app Web/PWA para Safari.',
        marks: ['macos', 'windows', 'linux', 'web'],
        badges: [
          {
            mark: 'web',
            sub: 'Acesso imediato',
            title: 'Web e Safari',
            href: '/conectar',
          },
        ],
        bullets: [
          'macOS com aceleração Metal e upscaling refinado para filmes e animação',
          'iPhone e iPad já acessam hoje via Safari (Adicionar à Tela de Início)',
          'Atalhos completos de teclado e busca instantânea',
          'Temas Carbono Escuro e Papel Claro sincronizados',
        ],
      },
    ],
  },
  roadmap: {
    title: 'Roadmap do Werk.',
    lead: 'Sem promessas vagas. Esta é a sequência exata do que já está no ar, do que chega na Fase 1 e do que entra na Fase 2.',
    phases: [
      {
        badge: 'No ar agora',
        tone: 'ok',
        title: 'Base multiplataforma',
        items: [
          {
            t: 'Player e biblioteca unificados',
            d: 'Início personalizável, busca, calendário, capas, notas e continuar de onde parou.',
          },
          {
            t: 'Central de Esportes v1',
            d: 'Aba própria com jogos ao vivo, times seguidos, escalações, tabela e modo sem spoiler.',
          },
          {
            t: 'TV ao vivo com canais mesclados',
            d: 'Favoritos no topo, canal anterior e troca automática quando um sinal cai.',
          },
          {
            t: 'Web, Desktop, Android, LG e Samsung',
            d: 'Incluindo builds leves validados para Smart TVs de 2020.',
          },
          {
            t: 'Pareamento por QR Code',
            d: 'Configure a TV direto pelo celular sem digitar senha.',
          },
        ],
      },
      {
        badge: 'Fase 1 · Em construção',
        tone: 'warn',
        title: 'Apps nativos e performance máxima',
        items: [
          {
            t: 'Werk Apple Nativo',
            d: 'iOS, iPadOS, tvOS e macOS com SwiftUI, Liquid Glass, Live Activities e Top Shelf.',
          },
          {
            t: 'Werk Android & TV Nativo',
            d: 'Compose + Compose for TV com motor duplo nativo, Watch Next e Google Play.',
          },
          {
            t: 'Guia 2D virtualizado a 60fps',
            d: 'Rolagem suave com milhares de canais até em TVs antigas.',
          },
          {
            t: 'Failover em 3 estágios',
            d: 'Erro fatal instantâneo, reconexão segurando o último quadro e rotação automática.',
          },
          {
            t: 'Ficha da partida sobre o vídeo',
            d: 'Stats, eventos, escalações e troca de sinal em 1 toque sem pausar o jogo.',
          },
        ],
      },
      {
        badge: 'Fase 2 · Próximo capítulo',
        tone: 'signal',
        title: 'Cinema espacial e recursos avançados',
        items: [
          {
            t: 'visionOS',
            d: 'Experiência espacial de cinema dedicada para Apple Vision.',
          },
          {
            t: 'Multiview (2-Up, 1+2 e 2×2)',
            d: 'Assista até 4 jogos ao mesmo tempo com troca instantânea do áudio em foco.',
          },
          {
            t: 'Downloads offline',
            d: 'Salve filmes e episódios no iPhone, iPad, Mac, Android e tablet.',
          },
          {
            t: 'DVR companheiro',
            d: 'Agende gravações automáticas com margem extra para prorrogação em esportes.',
          },
          {
            t: 'Canais virtuais e Watch Party',
            d: 'Canais 24/7 gerados da sua biblioteca e sessões sincronizadas com amigos.',
          },
          {
            t: 'Busca em linguagem natural',
            d: 'Encontre títulos descrevendo clima, época ou duração no seu catálogo local.',
          },
        ],
      },
    ],
  },
  connect: {
    title: 'Comece no Werk.',
    lead: 'Escolha seu plano, fale com nossa equipe no WhatsApp e receba tudo configurado para abrir na TV, no celular ou no computador.',
    stepsTitle: 'Como funciona',
    steps: [
      {
        t: 'Escolha seu plano',
        d: 'Canais 8K para TV ao vivo e esportes, ou Biblioteca sob medida para filmes e séries.',
      },
      {
        t: 'Fale com a gente',
        d: 'Tire dúvidas e receba seus dados de acesso diretamente pelo WhatsApp.',
      },
      {
        t: 'Abra e assista',
        d: 'Use o QR Code pelo celular para entrar na TV em segundos.',
      },
    ],
    optionsTitle: 'Planos disponíveis',
    devicesTitle: 'Funciona nas suas telas',
    helpCta: 'Falar no WhatsApp',
  },
  legal: {
    draft:
      'Rascunho temporário — o texto jurídico definitivo será publicado antes do lançamento público.',
    updated: 'Atualizado em 2026',
    terms: {
      title: 'Termos de uso',
      lead: 'Resumo provisório das condições de uso do site e do aplicativo Werk.',
      sections: [
        'O Werk é um aplicativo reprodutor de mídia agnóstico a fontes. Não fornecemos, hospedamos ou comercializamos conteúdo protegido por direitos autorais dentro do aplicativo.',
        'O usuário é responsável pelas fontes, listas e credenciais que conecta ao aplicativo.',
        'Os termos definitivos de assinatura, suporte e cancelamento serão incluídos nesta página antes da abertura comercial.',
      ],
    },
    privacy: {
      title: 'Política de privacidade',
      lead: 'Como o Werk trata preferências, pareamento por QR e dados locais.',
      sections: [
        'O pareamento por QR Code utiliza criptografia ponta a ponta entre o celular e a TV; o código e as credenciais nunca ficam visíveis ao servidor de troca.',
        'Preferências de tema, idioma e histórico de reprodução permanecem prioritariamente armazenados localmente no seu dispositivo.',
        'A política completa de privacidade e retenção de dados será publicada antes do lançamento comercial.',
      ],
    },
  },
  notfound: {
    title: 'Página não encontrada.',
    lead: 'O endereço que você abriu não existe ou foi movido.',
    home: 'Voltar para o início',
    apps: 'Ver apps e telas',
  },
  demos: {
    spoilerTitle: 'Modo sem spoiler',
    spoilerOn: 'Ativar sem spoiler',
    spoilerOff: 'Mostrar placar',
    spoilerLive: "AO VIVO · 68'",
    spoilerMasked: 'ARS v MCI · Ao vivo',
  },
};
