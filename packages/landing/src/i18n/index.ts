export type Lang = 'pt' | 'en';
import type { PageId } from './routes';
export type ShotId = 'home' | 'sports' | 'film' | 'live' | 'player' | 'subtitles' | 'settings' | 'sports-lineups' | 'sports-table';
export type Layout = 'right' | 'left' | 'bleed';
export type BgId = 'wall' | 'sports' | 'film' | 'tv' | 'player' | 'subtitles' | 'plan-8k' | 'plan-library';
export const bgFor: Record<ShotId, BgId> = { home: 'wall', sports: 'sports', film: 'film', live: 'tv', player: 'player', subtitles: 'subtitles', settings: 'subtitles', 'sports-lineups': 'sports', 'sports-table': 'sports' };

/** Placeholders: replace with the real WhatsApp number and the future automated "get connected" flow. */
export const CTA_HREF = 'https://wa.me/0000000000';
export const CONNECT_HREF = '/conectar';
export const connectHref = (lang: Lang) => (lang === 'pt' ? '/conectar' : '/en/connect');

type Spec = [label: string, value: string];
export type Chapter = { id: string; shot: ShotId; layout: Layout; title: string; claim: string; specs: Spec[] };

export type Dict = {
  htmlLang: string;
  meta: Record<PageId, [title: string, description: string]>;
  nav: { home: string; features: string; plans: string; faq: string; cta: string; menu: string; close: string; lang: string; connect: string; terms: string; privacy: string; legal: string; main: string; footer: string };
  connect: { title: string; lead: string; stepsTitle: string; steps: { t: string; d: string }[]; optionsTitle: string; devicesTitle: string; help: string; helpCta: string; flow: { title: string; lead: string; cta: string } };
  legal: { draft: string; todo: string; updated: string; terms: { title: string; lead: string; sections: string[] }; privacy: { title: string; lead: string; sections: string[] } };
  notfound: { title: string; lead: string; home: string; features: string };
  hero: { title: [string, string]; lead: string; facts: string; primary: string; secondary: string; alt: string };
  chapters: Chapter[];
  chaptersLabel: string;
  skip: string;
  compare: { title: string; lead: string; raw: string; werk: string; rows: { label: string; raw: string; werk: string }[] };
  plans: {
    title: string; lead: string; note: string;
    items: { name: string; tag: string; price: string; per: string; blurb: string; specs: Spec[]; cta: string }[];
  };
  faq: { title: string; items: { q: string; a: string }[] };
  final: { title: string; line: string; cta: string; secondary: string };
  footer: { line: string; legal: string };
  features: {
    title: string; lead: string; index: string;
    groups: { id: string; shot: ShotId; title: string; claim: string; specs: Spec[]; extra?: { shot: ShotId; alt: string }[] }[];
    platforms: { title: string; lead: string; items: string[] };
    service: { title: string; lead: string; items: { t: string; d: string }[] };
  };
};

const pt: Dict = {
  htmlLang: 'pt-BR',
  meta: {
    home: ['Werk. O app que transforma sua lista IPTV em biblioteca', 'Capas, notas, jogos do dia, guia de canais ao vivo, player completo e legendas sob controle. Canais 8K, filmes e séries em um app de verdade.'],
    features: ['Recursos do Werk: esportes, player, legendas e mais', 'O manual do Werk: aba de esportes, informações de cada título, navegação, TV ao vivo, player, legendas, imagem e som, tela por tela.'],
    connect: ['Conectar ao Werk: escolha o plano e comece', 'Escolha entre canais 8K e biblioteca sob medida, fale com a gente no WhatsApp e receba tudo configurado para abrir no app.'],
    terms: ['Termos de uso | Werk', 'Termos de uso do Werk.'],
    privacy: ['Política de privacidade | Werk', 'Como o Werk trata os seus dados.'],
    notfound: ['Página não encontrada | Werk', 'Esta página não existe.'],
  },
  nav: { home: 'Início', features: 'Recursos', plans: 'Planos', faq: 'Dúvidas', cta: 'Começar', menu: 'Menu', close: 'Fechar', lang: 'English', connect: 'Conectar', terms: 'Termos de uso', privacy: 'Privacidade', legal: 'Legal', main: 'Principal', footer: 'Rodapé' },
  hero: {
    title: ['Isto é um app.', 'Não uma lista.'],
    lead: 'O Werk transforma a sua lista de canais em uma biblioteca de verdade: capas, notas, jogos do dia e um player que respeita a sua tela.',
    facts: 'Web, Windows, macOS, Linux, Android, LG e Samsung',
    primary: 'Entrar pelo WhatsApp',
    secondary: 'Ver como funciona',
    alt: 'Tela inicial do Werk com o título em destaque e a fila Continuar assistindo',
  },
  chaptersLabel: 'Como funciona',
  skip: 'Ir para os planos',
  chapters: [
    {
      id: 'esportes', shot: 'sports', layout: 'right', title: 'Esportes',
      claim: 'Uma aba só para o jogo de hoje.',
      specs: [['Hoje', 'Jogos ao vivo e próximos, dia a dia'], ['Campeonatos', 'Páginas de competição, time e partida'], ['Seguindo', 'Times e ligas fixados no topo']],
    },
    {
      id: 'filmes', shot: 'film', layout: 'left', title: 'Filmes e séries',
      claim: 'Cada título com a sua página.',
      specs: [['Informações', 'Sinopse, nota, classificação e elenco'], ['Versões', 'Qualidade e áudio à sua escolha'], ['Imagem e som', 'HDR, Dolby Vision e Atmos quando o arquivo tem']],
    },
    {
      id: 'tv', shot: 'live', layout: 'right', title: 'TV ao vivo',
      claim: 'Os canais com guia, não só uma lista.',
      specs: [['Guia', 'Grade de programação por canal'], ['Agora', 'Pule direto para o que está passando'], ['Controle', 'Navegação por foco e celular pareado']],
    },
    {
      id: 'player', shot: 'player', layout: 'bleed', title: 'Player',
      claim: 'Apague a luz. O resto some.',
      specs: [['Capítulos', 'Pular abertura e próximo episódio'], ['Barra de tempo', 'Miniaturas ao arrastar'], ['Extras', 'Velocidade, timer para dormir e mini player']],
    },
    {
      id: 'legendas', shot: 'subtitles', layout: 'left', title: 'Legendas',
      claim: 'Do seu jeito, na hora.',
      specs: [['Idiomas', 'Ordem de preferência por idioma'], ['Sincronia', 'Ajuste o tempo enquanto assiste'], ['Tipos', 'Completa, SDH ou apenas forçadas']],
    },
  ],
  compare: {
    title: 'Lista IPTV comum, ou Werk.',
    lead: 'A diferença está no que você usa todos os dias.',
    raw: 'App de lista comum',
    werk: 'Werk',
    rows: [
      { label: 'Informações', raw: 'Só o nome do canal ou do arquivo', werk: 'Capa, sinopse, elenco e nota' },
      { label: 'Navegação', raw: 'Pastas e listas longas', werk: 'Início, busca, favoritos e histórico' },
      { label: 'Esportes', raw: 'Procurar o jogo canal por canal', werk: 'Aba própria com jogos e campeonatos' },
      { label: 'Legendas', raw: 'Ligar ou desligar', werk: 'Sincronia e idiomas ajustáveis' },
      { label: 'Reprodução', raw: 'Um player básico', werk: 'Capítulos, miniaturas e continuar de onde parou' },
    ],
  },
  plans: {
    title: 'Planos',
    lead: 'Dois jeitos de começar.',
    note: 'Valores de exemplo. Os números finais são confirmados no atendimento.',
    items: [
      {
        name: 'Canais 8K', tag: 'Lista de canais', price: '00', per: 'R$ por mês',
        blurb: 'Canais ao vivo em alta qualidade, prontos para abrir no Werk.',
        specs: [['Canais', 'Ao vivo, em alta qualidade'], ['No app', 'Aba de esportes e guia de canais'], ['Telas', 'TV, celular e computador']],
        cta: 'Quero este plano',
      },
      {
        name: 'Biblioteca sob medida', tag: 'Filmes e séries', price: '00', per: 'R$ por mês',
        blurb: 'Filmes e séries com capa, notas e legendas, configurados para o seu uso.',
        specs: [['Catálogo', 'Informações completas de cada título'], ['Ajustes', 'Qualidade e idioma escolhidos por você'], ['Instalação', 'Feita por nós']],
        cta: 'Quero este plano',
      },
    ],
  },
  faq: {
    title: 'Dúvidas',
    items: [
      { q: 'O Werk é um app de IPTV?', a: 'O Werk é o app que você usa para assistir. O serviço inclui uma lista IPTV de canais ao vivo em alta qualidade, e o app mostra tudo com capas, notas, guia de programação e player completo.' },
      { q: 'Em quais aparelhos funciona?', a: 'No navegador, no computador (Windows, Linux e macOS), no Android e nas TVs LG e Samsung.' },
      { q: 'Preciso entender de tecnologia?', a: 'Não. A configuração é feita por nós e o app abre pronto para assistir.' },
      { q: 'Posso usar o celular como controle?', a: 'Sim. Você pareia o celular com a TV e usa como controle remoto.' },
      { q: 'As legendas podem ser ajustadas?', a: 'Sim. Dá para acertar o tempo e escolher o tipo de legenda durante a reprodução.' },
      { q: 'Como funciona o pagamento?', a: 'Explicamos no atendimento. As condições finais ainda estão em definição.' },
    ],
  },
  connect: {
    title: 'Conectar',
    lead: 'Dois jeitos de começar. Nos dois, você abre o Werk e assiste.',
    stepsTitle: 'Como começa',
    steps: [
      { t: 'Escolha', d: 'Canais 8K, biblioteca sob medida, ou os dois.' },
      { t: 'Fale com a gente', d: 'Pelo WhatsApp, em português. Sem formulário.' },
      { t: 'Abra o app', d: 'Tudo chega configurado. Você só entra e assiste.' },
    ],
    optionsTitle: 'O que você pode escolher',
    devicesTitle: 'Onde você assiste',
    help: 'Prefere falar agora?',
    helpCta: 'Chamar no WhatsApp',
    flow: { title: 'Conexão automática', lead: 'Em breve você conecta sozinho, sem esperar.', cta: 'Conectar agora' },
  },
  legal: {
    draft: 'Rascunho. Este texto é provisório e será substituído antes da publicação.',
    todo: 'Texto a ser definido com o responsável jurídico.',
    updated: 'Atualizado em',
    terms: { title: 'Termos de uso', lead: 'As regras de uso do Werk e do serviço.', sections: ['Quem somos', 'O serviço', 'Conta e uso', 'Pagamento e cancelamento', 'Contato'] },
    privacy: { title: 'Política de privacidade', lead: 'Quais dados o Werk usa, para quê e com quem.', sections: ['Quais dados coletamos', 'Para que usamos', 'Com quem compartilhamos', 'Seus direitos', 'Contato'] },
  },
  notfound: { title: 'Esta página não existe', lead: 'O endereço mudou ou nunca existiu.', home: 'Ir para o início', features: 'Ver os recursos' },
  final: { title: 'Werk', line: 'Pronto para assistir?', cta: 'Entrar pelo WhatsApp', secondary: 'Conectar' },
  footer: { line: 'TV, filmes, séries e esportes.', legal: 'Todos os direitos reservados.' },
  features: {
    title: 'O manual.',
    lead: 'Tudo o que o Werk faz, uma tela de cada vez.',
    index: 'Neste manual',
    groups: [
      { id: 'esportes', shot: 'sports', title: 'Esportes', claim: 'Jogos do dia, campeonatos e os times que você segue. Do placar direto para a transmissão.', specs: [['Hoje', 'Ao vivo e próximos, por dia'], ['Páginas', 'Campeonato, time e partida'], ['Seguindo', 'Times e ligas fixados']], extra: [{ shot: 'sports-lineups', alt: 'Página da partida no Werk com placar, gols e escalações dos dois times' }, { shot: 'sports-table', alt: 'Classificação do campeonato no Werk, com pontos, vitórias e saldo de gols' }] },
      { id: 'informacoes', shot: 'film', title: 'Informações', claim: 'Capa, sinopse, elenco e nota de cada título. Você escolhe sabendo o que vai assistir.', specs: [['Título', 'Sinopse, nota e classificação'], ['Elenco', 'Fotos e personagens'], ['Versões', 'Qualidades e áudio disponíveis']] },
      { id: 'navegacao', shot: 'home', title: 'Navegação', claim: 'Início, busca, favoritos, histórico e calendário. Continue de onde parou.', specs: [['Início', 'Continuar assistindo e destaques'], ['Busca', 'Filmes, séries e canais'], ['Calendário', 'Lançamentos por dia']] },
      { id: 'tv', shot: 'live', title: 'TV ao vivo', claim: 'Canais com guia de programação, e o celular como controle da TV.', specs: [['Guia', 'Grade por canal'], ['Agora', 'Direto para o que está passando'], ['Controle', 'Celular pareado com a TV']] },
      { id: 'player', shot: 'player', title: 'Player', claim: 'Feito para sessões longas: capítulos, miniaturas na barra, velocidade, timer e mini player.', specs: [['Capítulos', 'Pular abertura'], ['Episódios', 'Próximo automático'], ['Janela', 'Picture-in-picture e mini player']] },
      { id: 'legendas', shot: 'subtitles', title: 'Legendas', claim: 'Idiomas em ordem de preferência, tipos de legenda e ajuste de tempo na hora.', specs: [['Idiomas', 'Ordem de preferência'], ['Tipos', 'Completa, SDH, forçada'], ['Tempo', 'Sincronia ajustável']] },
      { id: 'ajustes', shot: 'settings', title: 'Ajustes', claim: 'Reprodução, áudio, interface e atalhos. Preferências salvas na sua conta.', specs: [['Reprodução', 'Versões e próximo episódio'], ['Interface', 'Início e posters'], ['Atalhos', 'Teclado e controle']] },
    ],
    platforms: { title: 'Em todas as telas', lead: 'O mesmo Werk, onde você assiste.', items: ['Navegador', 'Windows, Linux e macOS', 'Android', 'LG webOS', 'Samsung Tizen'] },
    service: {
      title: 'O serviço', lead: 'Você não configura nada.',
      items: [{ t: 'Canais ao vivo', d: 'Lista em alta qualidade, pronta no app.' }, { t: 'Filmes e séries', d: 'Biblioteca configurada para o seu uso.' }, { t: 'Atendimento', d: 'Suporte direto, em português.' }],
    },
  },
};

const en: Dict = {
  htmlLang: 'en',
  meta: {
    home: ['Werk. The app that turns your IPTV list into a library', 'Artwork, ratings, today’s matches, a live channel guide, a full player and subtitles under control. 8K channels, movies and series in a real app.'],
    features: ['Werk features: sports, player, subtitles and more', 'The Werk manual: sports tab, title details, navigation, live TV, player, subtitles, picture and sound, screen by screen.'],
    connect: ['Get connected to Werk: pick a plan and start', 'Choose 8K channels or a library made to measure, message us on WhatsApp and get everything set up and ready to open in the app.'],
    terms: ['Terms of use | Werk', 'Werk terms of use.'],
    privacy: ['Privacy policy | Werk', 'How Werk handles your data.'],
    notfound: ['Page not found | Werk', 'This page does not exist.'],
  },
  nav: { home: 'Home', features: 'Features', plans: 'Plans', faq: 'FAQ', cta: 'Get started', menu: 'Menu', close: 'Close', lang: 'Português', connect: 'Get connected', terms: 'Terms of use', privacy: 'Privacy', legal: 'Legal', main: 'Main', footer: 'Footer' },
  hero: {
    title: ['This is an app.', 'Not a list.'],
    lead: 'Werk turns your channel list into a real library: artwork, ratings, today’s matches and a player that respects your screen.',
    facts: 'Web, Windows, macOS, Linux, Android, LG and Samsung',
    primary: 'Get access on WhatsApp',
    secondary: 'See how it works',
    alt: 'The Werk home screen with the featured title and the Continue watching row',
  },
  chaptersLabel: 'How it works',
  skip: 'Go to plans',
  chapters: [
    {
      id: 'sports', shot: 'sports', layout: 'right', title: 'Sports',
      claim: 'A tab just for today’s match.',
      specs: [['Today', 'Live and upcoming matches, day by day'], ['Competitions', 'Competition, team and match pages'], ['Following', 'Teams and leagues pinned to the top']],
    },
    {
      id: 'film', shot: 'film', layout: 'left', title: 'Movies and series',
      claim: 'Every title gets its own page.',
      specs: [['Details', 'Synopsis, rating, certificate and cast'], ['Versions', 'Quality and audio, your choice'], ['Picture and sound', 'HDR, Dolby Vision and Atmos when the file has them']],
    },
    {
      id: 'tv', shot: 'live', layout: 'right', title: 'Live TV',
      claim: 'Channels with a guide, not just a list.',
      specs: [['Guide', 'Schedule grid by channel'], ['Now', 'Jump straight to what is on'], ['Remote', 'Focus navigation and a paired phone']],
    },
    {
      id: 'player', shot: 'player', layout: 'bleed', title: 'Player',
      claim: 'Lights out. Everything else disappears.',
      specs: [['Chapters', 'Skip intro and next episode'], ['Seek bar', 'Thumbnails as you scrub'], ['Extras', 'Speed, sleep timer and mini player']],
    },
    {
      id: 'subtitles', shot: 'subtitles', layout: 'left', title: 'Subtitles',
      claim: 'Your way, on the spot.',
      specs: [['Languages', 'Preference order by language'], ['Timing', 'Adjust sync while you watch'], ['Types', 'Full, SDH or forced only']],
    },
  ],
  compare: {
    title: 'An ordinary IPTV list, or Werk.',
    lead: 'The difference is in what you use every day.',
    raw: 'Ordinary list app',
    werk: 'Werk',
    rows: [
      { label: 'Details', raw: 'Just a channel or file name', werk: 'Artwork, synopsis, cast and rating' },
      { label: 'Navigation', raw: 'Folders and long lists', werk: 'Home, search, favourites and history' },
      { label: 'Sports', raw: 'Hunt for the match channel by channel', werk: 'A tab with matches and competitions' },
      { label: 'Subtitles', raw: 'On or off', werk: 'Adjustable timing and languages' },
      { label: 'Playback', raw: 'A basic player', werk: 'Chapters, thumbnails and resume' },
    ],
  },
  plans: {
    title: 'Plans',
    lead: 'Two ways to start.',
    note: 'Example prices. Final numbers are confirmed when you get in touch.',
    items: [
      {
        name: '8K channels', tag: 'Channel list', price: '00', per: '$ per month',
        blurb: 'High quality live channels, ready to open in Werk.',
        specs: [['Channels', 'Live, in high quality'], ['In the app', 'Sports tab and channel guide'], ['Screens', 'TV, phone and computer']],
        cta: 'I want this plan',
      },
      {
        name: 'Tailored library', tag: 'Movies and series', price: '00', per: '$ per month',
        blurb: 'Movies and series with artwork, ratings and subtitles, set up for how you watch.',
        specs: [['Catalogue', 'Full details for every title'], ['Settings', 'Quality and language chosen by you'], ['Setup', 'Done by us']],
        cta: 'I want this plan',
      },
    ],
  },
  faq: {
    title: 'FAQ',
    items: [
      { q: 'Is Werk an IPTV app?', a: 'Werk is the app you watch in. The service includes a high quality IPTV list of live channels, and the app shows it all with artwork, ratings, a programme guide and a full player.' },
      { q: 'Which devices does it run on?', a: 'In the browser, on computers (Windows, Linux and macOS), on Android and on LG and Samsung TVs.' },
      { q: 'Do I need to be technical?', a: 'No. We do the setup and the app opens ready to watch.' },
      { q: 'Can I use my phone as a remote?', a: 'Yes. Pair your phone with the TV and use it as the remote.' },
      { q: 'Can subtitles be adjusted?', a: 'Yes. You can fix the timing and choose the subtitle type while you watch.' },
      { q: 'How does payment work?', a: 'We explain when you get in touch. Final terms are still being defined.' },
    ],
  },
  connect: {
    title: 'Get connected',
    lead: 'Two ways to start. In both, you open Werk and watch.',
    stepsTitle: 'How it starts',
    steps: [
      { t: 'Choose', d: '8K channels, a library made to measure, or both.' },
      { t: 'Talk to us', d: 'On WhatsApp. No form to fill in.' },
      { t: 'Open the app', d: 'Everything arrives set up. You sign in and watch.' },
    ],
    optionsTitle: 'What you can choose',
    devicesTitle: 'Where you watch',
    help: 'Prefer to talk now?',
    helpCta: 'Message us on WhatsApp',
    flow: { title: 'Automatic connection', lead: 'Soon you will connect on your own, with no wait.', cta: 'Connect now' },
  },
  legal: {
    draft: 'Draft. This text is a placeholder and will be replaced before publication.',
    todo: 'Text to be defined with the legal owner.',
    updated: 'Updated',
    terms: { title: 'Terms of use', lead: 'The rules for using Werk and the service.', sections: ['Who we are', 'The service', 'Account and use', 'Payment and cancellation', 'Contact'] },
    privacy: { title: 'Privacy policy', lead: 'What data Werk uses, what for, and who sees it.', sections: ['What data we collect', 'What we use it for', 'Who we share it with', 'Your rights', 'Contact'] },
  },
  notfound: { title: 'This page does not exist', lead: 'The address changed or never existed.', home: 'Go to the home page', features: 'See the features' },
  final: { title: 'Werk', line: 'Ready to watch?', cta: 'Get access on WhatsApp', secondary: 'Connect' },
  footer: { line: 'TV, movies, series and sports.', legal: 'All rights reserved.' },
  features: {
    title: 'The manual.',
    lead: 'Everything Werk does, one screen at a time.',
    index: 'In this manual',
    groups: [
      { id: 'sports', shot: 'sports', title: 'Sports', claim: 'Today’s matches, competitions and the teams you follow. From the score straight to the broadcast.', specs: [['Today', 'Live and upcoming, by day'], ['Pages', 'Competition, team and match'], ['Following', 'Teams and leagues pinned']], extra: [{ shot: 'sports-lineups', alt: 'The Werk match page with the score, goals and both starting line-ups' }, { shot: 'sports-table', alt: 'The league table in Werk, with points, wins and goal difference' }] },
      { id: 'details', shot: 'film', title: 'Details', claim: 'Artwork, synopsis, cast and rating for every title. You choose knowing what you are about to watch.', specs: [['Title', 'Synopsis, rating and certificate'], ['Cast', 'Photos and characters'], ['Versions', 'Qualities and audio available']] },
      { id: 'navigation', shot: 'home', title: 'Navigation', claim: 'Home, search, favourites, history and calendar. Pick up where you left off.', specs: [['Home', 'Continue watching and highlights'], ['Search', 'Movies, series and channels'], ['Calendar', 'Releases by day']] },
      { id: 'tv', shot: 'live', title: 'Live TV', claim: 'Channels with a programme guide, and your phone as the TV remote.', specs: [['Guide', 'Grid by channel'], ['Now', 'Straight to what is on'], ['Remote', 'Phone paired with the TV']] },
      { id: 'player', shot: 'player', title: 'Player', claim: 'Made for long sessions: chapters, seek thumbnails, speed, timer and a mini player.', specs: [['Chapters', 'Skip intro'], ['Episodes', 'Automatic next'], ['Window', 'Picture-in-picture and mini player']] },
      { id: 'subtitles', shot: 'subtitles', title: 'Subtitles', claim: 'Languages in order of preference, subtitle types and timing adjusted on the spot.', specs: [['Languages', 'Preference order'], ['Types', 'Full, SDH, forced'], ['Timing', 'Adjustable sync']] },
      { id: 'settings', shot: 'settings', title: 'Settings', claim: 'Playback, audio, interface and shortcuts. Preferences saved to your account.', specs: [['Playback', 'Versions and next episode'], ['Interface', 'Home and posters'], ['Shortcuts', 'Keyboard and remote']] },
    ],
    platforms: { title: 'On every screen', lead: 'The same Werk, wherever you watch.', items: ['Browser', 'Windows, Linux and macOS', 'Android', 'LG webOS', 'Samsung Tizen'] },
    service: {
      title: 'The service', lead: 'You never set anything up.',
      items: [{ t: 'Live channels', d: 'A high quality list, ready in the app.' }, { t: 'Movies and series', d: 'A library configured for how you watch.' }, { t: 'Support', d: 'Direct help, in your language.' }],
    },
  },
};

export const dict: Record<Lang, Dict> = { pt, en };
