# Habr deep research - how to write a successful article and avoid AI-slop

## 1. Habr audience and what works

Habr is the largest Russian-language IT community. Audience: senior engineers,
tech leads, DevOps, curious students. They value:

- First-person, concrete, opinionated writing.
- Working code, real numbers, real screenshots, reproducible steps.
- Honesty about failures and trade-offs.
- Humor and personal voice.
- Short paragraphs, code blocks, images.

They punish:
- Marketing fluff, "revolutionary" claims, buzzword salads.
- Generic AI-style text (repetitive structure, hedging, "In today's fast-paced
  world...").
- Articles that read like a translated README with no human behind them.
- Clickbait titles without substance.

## 2. The Habr algorithm and engagement

- Habr ranks by views, upvotes (plus), comments, and "hubs" (topics).
- A good article gets 5k-50k views in the first week; viral ones 100k+.
- Comments are the strongest signal: articles that spark discussion rank higher.
- Publishing time: Tuesday-Thursday, 9:00-11:00 Moscow time.
- Hub selection matters: pick 2-4 relevant hubs. Do not spam unrelated hubs.
- Tags: 5-10 precise tags.

## 3. Structure of a successful Habr article

1. Title: concrete, intriguing, no clickbait.
2. Lead (first 2-3 sentences): the hook.
3. Problem statement: the pain, with specifics.
4. Solution overview: what you built, in one paragraph.
5. Deep dive: architecture, decisions, trade-offs, code snippets.
6. Numbers / benchmarks / screenshots.
7. What went wrong / what I learned (honesty section).
8. Conclusion + call to action.
9. Links.

Length: 3000-8000 characters is the sweet spot.

## 4. Anti-AI-slop checklist

AI-slop markers to avoid:
- "In today's fast-paced world of software development..."
- "Let's dive in!" / "Without further ado"
- "It's worth noting that..." / "It's important to note..."
- "Furthermore," / "Moreover," / "Additionally," as paragraph starters
- Perfectly balanced 3-point lists that all sound the same
- Hedging: "might", "could potentially", "arguably"
- Em-dash overuse in every sentence
- "I hope this helps!" / "Happy coding!"
- Generic conclusions: "In conclusion, X is a powerful tool..."
- Stock phrases: "game-changer", "revolutionary", "seamless"

Anti-slop practices:
- Write in your own voice, with your own quirks and opinions.
- Include specific, verifiable details only you would know.
- Show real failures and ugly code, not just the happy path.
- Use "I" and "we" naturally; take positions.
- Vary sentence length; mix short punchy lines with longer explanations.
- Include at least one screenshot or diagram you actually captured.
- Reference real commits, issues, or PRs.
- Acknowledge uncertainty: "я не уверен", "возможно, я ошибаюсь".
- Read aloud; if it sounds like a press release, rewrite.

## 5. Habr-specific formatting

- Use H2/H3 headings, code blocks with language tags, images with captions.
- Habr supports polls, spoilers, and "cut" (<!--cut-->) for the feed preview.
- Put a <!--cut--> after the lead so the feed shows only the hook.
- Images: upload to Habr's image host; use descriptive alt text.
- Code: keep snippets under ~30 lines; link to the repo for full code.

## 6. Title ideas for sqlx-admin

- "Как я написал админку для Rust, которая живёт в одном бинаре"
- "sqlx-admin: админ-панель для Axum/Actix без ORM и Node.js"
- "Админка в одном бинаре: как я перестал писать CRUD-экраны руками"
- "От pg_catalog до Askama: как устроена админка на Rust"

Best: concrete + personal + intriguing. Avoid "Revolutionary admin panel for Rust".

## 7. Article outline (draft)

Title: "Как я написал админку для Rust, которая живёт в одном бинаре"

1. Лид: боль + решение + ссылка.
2. Проблема: каждый сервис на Rust рано или поздно требует админку.
3. Ограничения, которые я себе поставил.
4. Архитектура: pg_catalog -> SchemaGraph -> QueryBuilder -> Askama.
5. Безопасность как фича: allowlist, binds, CSRF, read-only, masking, audit.
6. Два фреймворка, один core: e2e-тест на byte-identical.
7. Что пошло не так (честная секция).
8. Цифры и скриншоты.
9. Что дальше и как попробовать.
10. Ссылки.

## 8. Sources

- Habr writing guidelines
- Habr "how to write" posts by @marks, @alizar
- Anti-AI-slop: humanizer skill, "signs of AI writing" guides
