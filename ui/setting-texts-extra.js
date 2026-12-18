"use strict";

// Launcher-owned texts of settings.ini keys that larp's own locales do not have (larp's
// locales/<lang>.json win where they exist; app.js uses these only to fill gaps).
// LARP_EXTRA_TEXT: { <lang>: { <settings.ini key>: { label, about } } }
// A test checks that every key of the default settings.ini has a text in every language,
// from larp's table (larp-settings-i18n.js) or from here.

window.LARP_EXTRA_TEXT = {
 "de": {
  "volumetrics_quality": {
   "label": "Volumetrik-Qualität",
   "about": "Qualität volumetrischer Effekte (Nebel, Lichtstrahlen)."
  },
  "pipeline_cache_dir": {
   "label": "Pipeline-Cache-Ordner",
   "about": "Wo kompilierte Pipelines (die Blobs des Treibers) und die Listen der Pipelines des Titels liegen, anstelle des Ordners „pipelines“ im Cache. Ein Pfad mit „;“ oder „#“ lässt sich hier nicht eintragen (die Variable nimmt ihn). Gilt ab dem nächsten Start; LARP_PIPELINE_CACHE_DIR hat Vorrang."
  },
  "keep_graphics_pipelines": {
   "label": "Grafik-Pipelines im RAM halten",
   "about": "Hält vorgewärmte Grafik-Pipelines im Arbeitsspeicher. Nur auf PCs mit 64 GB oder mehr installiertem Arbeitsspeicher und genug Commit-Reserve einschalten. Gilt ab dem nächsten Start; LARP_KEEP_GRAPHICS_PIPELINES hat Vorrang."
  }
 },
 "de-CH": {
  "volumetrics_quality": {
   "label": "Volumetrik-Qualität",
   "about": "Qualität vo volumetrische Effekt (Näbel, Liechtstrahle)."
  },
  "pipeline_cache_dir": {
   "label": "Pipeline-Cache-Ordner",
   "about": "Wo kompilierti Pipelines (d Blobs vom Treiber) und d Liste vo de Pipelines vom Titel ligged, statt im Ordner «pipelines» im Cache. En Pfad mit «;» oder «#» chasch da nöd iitrage (d Variable nimmt en). Gilt ab em nächste Start; LARP_PIPELINE_CACHE_DIR hät Vorrang."
  },
  "keep_graphics_pipelines": {
   "label": "Grafik-Pipelines im RAM bhalte",
   "about": "Bhaltet vorgwärmti Grafik-Pipelines im Arbetsspeicher. Nur uf PCs mit 64 GB oder meh installiertem Arbetsspeicher und gnueg Commit-Reserve iischalte. Gilt ab em nächste Start; LARP_KEEP_GRAPHICS_PIPELINES hät Vorrang."
  }
 },
 "en": {
  "volumetrics_quality": {
   "label": "Volumetrics quality",
   "about": "Quality of volumetric effects (fog, light shafts)."
  },
  "pipeline_cache_dir": {
   "label": "Pipeline cache folder",
   "about": "Where compiled pipelines (the driver's blobs) and the lists of the title's pipelines are kept, in place of the `pipelines` folder of the cache. A path with `;` or `#` in it cannot be written here (the variable takes any). Takes effect at the next start; LARP_PIPELINE_CACHE_DIR wins over it."
  },
  "keep_graphics_pipelines": {
   "label": "Keep graphics pipelines in RAM",
   "about": "Keeps warmed graphics pipelines resident in system RAM. Enable only on PCs with 64 GB or more of installed system RAM and sufficient commit headroom. Takes effect at the next start; LARP_KEEP_GRAPHICS_PIPELINES wins."
  }
 },
 "es": {
  "volumetrics_quality": {
   "label": "Calidad volumétrica",
   "about": "Calidad de los efectos volumétricos (niebla, haces de luz)."
  },
  "pipeline_cache_dir": {
   "label": "Carpeta de la caché de pipelines",
   "about": "Dónde se guardan los pipelines compilados (los blobs del controlador) y las listas de pipelines del título, en lugar de la carpeta `pipelines` de la caché. Una ruta con `;` o `#` no se puede escribir aquí (la variable sí la acepta). Se aplica en el próximo inicio; LARP_PIPELINE_CACHE_DIR tiene prioridad."
  },
  "keep_graphics_pipelines": {
   "label": "Mantener pipelines gráficos en la RAM",
   "about": "Mantiene los pipelines gráficos precalentados residentes en la RAM del sistema. Actívalo solo en PC con 64 GB o más de RAM instalada y margen de memoria comprometida suficiente. Se aplica en el próximo inicio; LARP_KEEP_GRAPHICS_PIPELINES tiene prioridad."
  }
 },
 "fr": {
  "volumetrics_quality": {
   "label": "Qualité volumétrique",
   "about": "Qualité des effets volumétriques (brouillard, rayons de lumière)."
  },
  "pipeline_cache_dir": {
   "label": "Dossier du cache de pipelines",
   "about": "Où sont conservés les pipelines compilés (les blobs du pilote) et les listes de pipelines du titre, à la place du dossier `pipelines` du cache. Un chemin contenant `;` ou `#` ne peut pas être saisi ici (la variable l'accepte). Pris en compte au prochain démarrage ; LARP_PIPELINE_CACHE_DIR est prioritaire."
  },
  "keep_graphics_pipelines": {
   "label": "Garder les pipelines graphiques en RAM",
   "about": "Garde les pipelines graphiques préchauffés résidents dans la RAM système. À activer uniquement sur les PC avec 64 Go ou plus de RAM installée et une marge de mémoire allouée suffisante. Pris en compte au prochain démarrage ; LARP_KEEP_GRAPHICS_PIPELINES est prioritaire."
  }
 },
 "pt-BR": {
  "volumetrics_quality": {
   "label": "Qualidade volumétrica",
   "about": "Qualidade dos efeitos volumétricos (névoa, feixes de luz)."
  },
  "pipeline_cache_dir": {
   "label": "Pasta do cache de pipelines",
   "about": "Onde ficam os pipelines compilados (os blobs do driver) e as listas de pipelines do título, no lugar da pasta `pipelines` do cache. Um caminho com `;` ou `#` não pode ser escrito aqui (a variável aceita). Vale a partir da próxima inicialização; LARP_PIPELINE_CACHE_DIR tem prioridade."
  },
  "keep_graphics_pipelines": {
   "label": "Manter pipelines gráficos na RAM",
   "about": "Mantém os pipelines gráficos pré-aquecidos residentes na RAM do sistema. Ative só em PCs com 64 GB ou mais de RAM instalada e folga de memória comprometida suficiente. Vale a partir da próxima inicialização; LARP_KEEP_GRAPHICS_PIPELINES tem prioridade."
  }
 }
};
