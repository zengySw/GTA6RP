# DreamRP: промпты для фотографий

Как пользоваться:

1. Каждый блок ниже — один готовый промпт. Копируйте весь блок целиком: общий стиль уже вшит в каждый, поэтому серия получится единой.
2. Одна генерация — одна картинка. Из вариантов берите тот, где меньше всего «нейронности»: кривых пальцев, каши в деталях, пластиковых поверхностей, светящегося всего подряд.
3. Сохраняйте файл **ровно под указанным именем** в папку `design/incoming-art/`. Если генератор сам назвал файл иначе, переименуйте.
4. Размер: не меньше указанного. Если генератор столько не умеет, берите максимум и его встроенный апскейл. Свой апскейл не нужен.
5. Формат JPEG (PNG тоже подойдёт, я конвертирую сам).
6. Когда сохраните, напишите мне, какие файлы готовы. Я проверю имена, размеры и качество и вставлю их в дизайн.

Для Midjourney: добавьте в конец промпта `--ar 16:9 --style raw` (для `auth-bg` — `--ar 4:5`, для `avatar-player` — `--ar 1:1`), а строку «Deliver…» уберите.
Для ChatGPT и похожих: оставляйте промпт как есть, последняя строка просит отдать файл с нужным именем.

Приоритет: сначала P1 (без них дизайн не собрать), потом P2, P3 по желанию.

---

## P1 · Главный экран и вход

### 1. `hero-season2.jpg` · 3200×1800 (минимум 2880×1620) · 16:9
Где: фон главного экрана, сезон «Неоновый прилив». Слева текст, внизу полоса новостей, поэтому левая часть и низ должны быть спокойными.

```
Realistic cinematic documentary photograph. A coastal boulevard in a fictional subtropical city just after sunset, at the end of blue hour: the last thin band of amber and coral afterglow sits on the ocean horizon, palm silhouettes, a row of 1930s art-deco hotels on the right side with a few warm-lit windows and one restrained pink neon tube outline on a single facade, wet asphalt softly reflecting the sky. Far away near the horizon, two faint red tail-light streaks hint at a night race. Composition for a website hero: the left 45% of the frame is calm and low-detail (open sky fading to dark, dark water); the hotels and palms occupy the right 55-90% of the width; the horizon sits at about 60% of the image height; the bottom 30% is a quiet dark road surface with soft reflections and no cars or objects. Wide 24mm lens at eye level.
Style: 35mm film look (Cinestill 800T), natural light, real-world textures (weathered stucco, salt-stained concrete, wet asphalt, peeling paint), restrained colour grade with deep navy and charcoal shadows, warm amber and coral highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon overload, purple and cyan glow everywhere, HDR look, oversaturation, oversharpening, glossy plastic surfaces, perfect symmetry, fantasy sky, decorative lens flares, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. People only tiny and distant, faces not readable.
Deliver exactly one image, 3200x1800 px, as a downloadable JPEG file named exactly hero-season2.jpg.
```

### 2. `auth-bg.jpg` · 2400×3000 · 4:5 (вертикальная)
Где: экраны входа и регистрации, фото рядом с формой.

```
Realistic cinematic documentary photograph, portrait orientation. View from a quiet rooftop terrace at dusk over a fictional subtropical coastal city: in the foreground a weathered concrete parapet, a single empty lounge chair and a potted palm; beyond them the city skyline and the ocean under a fading amber-to-rose afterglow, the first city lights turning on. Calm, intimate, inviting, like the moment before a night out. Main interest in the upper two thirds; the lower third darker and simple.
Style: 35mm film look (Kodak Portra 800), natural light, real-world textures (weathered stucco, salt-stained concrete, worn fabric), restrained colour grade with deep navy and charcoal shadows, warm amber and coral highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon overload, purple and cyan glow, HDR look, oversaturation, oversharpening, glossy plastic surfaces, fantasy sky, decorative lens flares, illustration or 3D-render look. No people. No text, letters, readable signs, logos, brand names, watermarks or frames.
Deliver exactly one image, 2400x3000 px, as a downloadable JPEG file named exactly auth-bg.jpg.
```

---

## P1 · Серверы (у каждого своё настроение)

Где: миниатюры в списке (обрезаются в квадрат) и шапка панели сервера (широкая полоса). Поэтому главный объект — **в центральных 50% кадра**.

### 3. `server-sunset.jpg` · 2400×1350 · 16:9 · тёплый янтарь

```
Realistic cinematic documentary photograph. Golden-hour beach promenade in a fictional subtropical city: the low sun just above the ocean, long shadows of palms across a pastel art-deco walkway, a weathered wooden lifeguard tower, a few distant strolling people. Warm amber mood. The lifeguard tower and the sun sit in the central 50% of the frame so the image survives a square crop.
Style: 35mm film look (Kodak Portra 800), natural light, real-world textures (weathered paint, sand, salt-stained concrete), restrained colour grade with deep navy shadows and warm amber highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon, purple and cyan glow, HDR look, oversaturation, oversharpening, glossy plastic surfaces, perfect symmetry, fantasy sky, decorative lens flares, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. People only tiny and distant, faces not readable.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-sunset.jpg.
```

### 4. `server-midnight.jpg` · 2400×1350 · 16:9 · ночной синий + натриевые фонари

```
Realistic cinematic documentary photograph. Downtown of a fictional subtropical city at midnight in light rain: a narrow street between art-deco and mid-century buildings, sodium-vapour street lamps, wet asphalt reflections, steam rising from a street grate, one late-night diner window glowing warm. Cool navy mood with warm sodium accents. The glowing diner and the street perspective sit in the central 50% of the frame.
Style: 35mm film look (Cinestill 800T), real-world textures (wet asphalt, grimy brick, rusted fire escapes), restrained colour grade with deep navy and charcoal shadows, warm sodium-orange highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon overload, purple and cyan glow, HDR look, oversaturation, oversharpening, glossy plastic surfaces, perfect symmetry, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. People only tiny and distant, faces not readable.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-midnight.jpg.
```

### 5. `server-harbor.jpg` · 2400×1350 · 16:9 · стальной синий рассвет

```
Realistic cinematic documentary photograph. An industrial container port at dawn in a fictional coastal city: gantry cranes in silhouette, stacked shipping containers in muted rust and faded teal, calm water with long reflections, low mist, first pale light with a thin warm line on the horizon. Steel-blue mood. The cranes sit in the central 50% of the frame.
Style: 35mm film look (Kodak Portra 400), natural light, real-world textures (rust, chipped paint, wet concrete), restrained colour grade with deep navy shadows and a thin warm amber horizon, muted midtones, fine film grain, natural depth of field.
Avoid: neon, purple glow, HDR look, oversaturation, oversharpening, glossy plastic surfaces, perfect symmetry, fantasy sky, illustration or 3D-render look. Containers must have no company names, logos or text. No letters, readable signs, brand names, watermarks or frames. No people.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-harbor.jpg.
```

### 6. `server-coral-keys.jpg` · 2400×1350 · 16:9 · бирюза на позднем солнце

```
Realistic cinematic documentary photograph, low drone height. A chain of small tropical islands connected by a long low concrete bridge over shallow turquoise water, late afternoon, a few mangrove islets, one small fishing boat far away. The bridge leads from the centre of the frame towards the horizon. Turquoise water toned down by a warm late-afternoon grade.
Style: 35mm film look (Kodak Portra 400), natural light, real-world textures (weathered concrete, sandbars, ripples), restrained colour grade with deep navy shadows, warm amber light, muted midtones, fine film grain, natural haze.
Avoid: neon, HDR look, oversaturation, postcard-perfect water, oversharpening, perfect symmetry, fantasy sky, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. No people.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-coral-keys.jpg.
```

### 7. `server-mangrove.jpg` · 2400×1350 · 16:9 · глубокий зелёный и туман

```
Realistic cinematic documentary photograph. A misty mangrove swamp in early morning: tangled roots, still dark water, a flat-bottom airboat moored at a weathered wooden dock, soft fog, hazy sun glowing behind the trees. Deep green and muted gold mood. The dock and the airboat sit in the central 50% of the frame.
Style: 35mm film look (Kodak Portra 800), natural light, real-world textures (rotting wood, mud, moss, peeling paint on the boat), restrained colour grade with deep green-black shadows and soft gold highlights, muted midtones, fine film grain, natural depth of field.
Avoid: neon, glowing fantasy forest, HDR look, oversaturation, oversharpening, glossy plastic surfaces, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, watermarks or frames. No people.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-mangrove.jpg.
```

### 8. `server-ember.jpg` · 2400×1350 · 16:9 · ржавый оранжевый, промзона

```
Realistic cinematic documentary photograph. An abandoned industrial waterfront at dusk: a rusted warehouse, a sagging chain-link fence, an old crane, steam drifting from a pipe, the sky burnt orange behind. Moody, slightly dangerous, ember-orange and charcoal mood. The warehouse and the crane sit in the central 50% of the frame.
Style: 35mm film look (Cinestill 800T), natural light, real-world textures (rust, broken glass, cracked concrete, weeds), restrained colour grade with deep charcoal shadows and ember-orange highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: fire explosions, neon, HDR look, oversaturation, oversharpening, illustration or 3D-render look. No text, letters, readable signs, graffiti with words, logos, brand names, watermarks or frames. No people.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly server-ember.jpg.
```

---

## P2 · Новости

Где: главная новость (большая плитка, текст снизу) и карточки. Нижняя треть — темнее и проще.

### 9. `news-night-races.jpg` · 2400×1350 · 16:9 · «Ночные гонки возвращаются»

```
Realistic cinematic documentary photograph. The start of an illegal night street race on an empty industrial road: two generic modern sports cars seen from behind side by side with glowing red tail lights, a person standing between them with one arm raised about to signal the start, a small crowd silhouetted at the roadside, wet asphalt, sodium street light, light haze. The cars are generic and unrecognizable: no brand badges, no logos, no license plates. Main action in the upper two thirds; bottom third darker road surface.
Style: 35mm film look (Cinestill 800T), real-world textures (wet asphalt, tyre marks, chain-link fence), restrained colour grade with deep navy and charcoal shadows, warm sodium and red tail-light highlights, muted midtones, fine film grain, soft highlight halation, slight motion blur in the crowd.
Avoid: neon overload, purple and cyan glow, HDR look, oversaturation, oversharpening, glossy toy-like cars, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. Faces not readable.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-night-races.jpg.
```

### 10. `news-flamingo-noir.jpg` · 2400×1350 · 16:9 · «Клуб Flamingo Noir»

```
Realistic cinematic documentary photograph. The exterior of a 1930s art-deco nightclub at night in a fictional subtropical city: a curved white facade with rounded corners, a short line of well-dressed people at the entrance seen from the side and behind, a doorman, a single pink neon flamingo shape on the wall (no letters), warm light spilling onto a wet sidewalk. Main interest in the upper two thirds; bottom third darker street.
Style: 35mm film look (Cinestill 800T), real-world textures (stucco, chrome railings, wet pavement), restrained colour grade with deep navy shadows, warm amber light and one pink accent, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon overload, purple and cyan glow, HDR look, oversaturation, oversharpening, glossy plastic surfaces, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. Faces not readable.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-flamingo-noir.jpg.
```

### 11. `news-police-reform.jpg` · 2400×1350 · 16:9 · «Полицейская реформа»

```
Realistic cinematic documentary photograph. A city intersection at night just after rain: red and blue emergency lights reflecting on wet asphalt and on dark shop windows, the light source (a patrol car) out of focus at the edge of the frame with no visible markings or text, a strip of plain unmarked barrier tape in the foreground, shallow depth of field. Tense documentary feel. Bottom third darker.
Style: 35mm film look (Cinestill 800T), real-world textures (wet asphalt, puddles, grimy glass), restrained colour grade with deep navy and charcoal shadows, red and blue light kept soft and not oversaturated, muted midtones, fine film grain, soft highlight halation.
Avoid: neon overload, HDR look, oversaturation, oversharpening, illustration or 3D-render look. No text, letters, readable signs, words on the tape, logos, brand names, license plates, police insignia, watermarks or frames. No readable faces.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-police-reform.jpg.
```

### 12. `news-marina.jpg` · 2400×1350 · 16:9 · «Недвижимость на марине»

```
Realistic cinematic documentary photograph. A luxury marina at sunset in a fictional subtropical city: white motor yachts moored along wooden piers, a modern glass residential tower behind with a few lit penthouse windows, calm water reflecting a coral sky. Main interest in the upper two thirds; bottom third calm dark water.
Style: 35mm film look (Kodak Portra 400), natural light, real-world textures (teak decks, ropes, weathered pier wood), restrained colour grade with deep navy shadows and warm coral highlights, muted midtones, fine film grain, soft highlight halation, natural depth of field.
Avoid: neon, HDR look, oversaturation, oversharpening, glossy plastic surfaces, perfect symmetry, illustration or 3D-render look. No boat names, text, letters, readable signs, logos, brand names, watermarks or frames. People only tiny and distant.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-marina.jpg.
```

### 13. `news-coral-keys.jpg` · 2400×1350 · 16:9 · «Coral Keys: hardcore-сервер»

```
Realistic cinematic documentary photograph. A remote tropical island with a tough, isolated mood: a lone weathered unbranded pickup truck on a sandy track next to a ruined concrete pier, sparse wind-bent palms, turquoise water, harsh late-afternoon sun. Main interest in the upper two thirds; bottom third simple sand.
Style: 35mm film look (Kodak Portra 400), natural light, real-world textures (rust, cracked concrete, dry grass, sand), restrained colour grade with deep navy shadows and warm amber light, muted midtones, fine film grain, natural haze.
Avoid: neon, HDR look, oversaturation, postcard-perfect water, oversharpening, glossy plastic surfaces, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, license plates, watermarks or frames. No people.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-coral-keys.jpg.
```

### 14. `news-mangrove.jpg` · 2400×1350 · 16:9 · «Экспедиции в Mangrove»

```
Realistic cinematic documentary photograph, low angle from the water. An airboat gliding fast through a narrow mangrove channel at sunrise, spray and motion blur on the water, the driver small and unrecognizable, fog between the trees, golden light. Main action in the upper two thirds; bottom third dark water.
Style: 35mm film look (Kodak Portra 800), natural light, real-world textures (mud, roots, spray, worn boat paint), restrained colour grade with deep green-black shadows and warm gold highlights, muted midtones, fine film grain, natural motion blur.
Avoid: neon, glowing fantasy forest, HDR look, oversaturation, oversharpening, illustration or 3D-render look. No text, letters, readable signs, logos, brand names, watermarks or frames. Face not readable.
Deliver exactly one image, 2400x1350 px, as a downloadable JPEG file named exactly news-mangrove.jpg.
```

---

## P3 · По желанию

### 15. `avatar-player.jpg` · 1024×1024 · 1:1
Где: аватар в профиле и в шапке. Лица — самое слабое место генераторов. Если выйдет неестественно, лучше обойтись инициалами, это будет выглядеть дороже.

```
Realistic candid portrait photograph of a fictional man in his early thirties, head and shoulders, three-quarter view, looking slightly off camera, short dark hair, light stubble, a linen shirt, standing on a balcony at dusk with warm rim light from the sunset and blurred city lights behind. Natural skin texture with pores and small imperfections, no retouching, not a celebrity, face centred in the frame.
Style: 85mm lens, 35mm film look (Kodak Portra 800), restrained colour grade with deep navy shadows and warm amber highlights, fine film grain, shallow depth of field.
Avoid: plastic skin, perfect symmetry, oversharpening, HDR look, neon glow, illustration or 3D-render look. No text, logos, watermarks or frames.
Deliver exactly one image, 1024x1024 px, as a downloadable JPEG file named exactly avatar-player.jpg.
```
