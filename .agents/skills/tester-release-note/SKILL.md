---
name: tester-release-note
description: Generate a short Ukrainian release announcement for the community testers group with a Google Play link. Invoke only when the user explicitly requests it (for example, asking for a tester release note or invoking this skill by name). Do not invoke automatically.
---

# Tester Release Note

Generate a short Ukrainian announcement for a new release or test build for the community testers group.

## Data Sources
- Get the version number and list of changes from the user's message, `CHANGELOG`, `git log` / tags, or `Cargo.toml` (depending on what the user specifies).
- Do not invent changes that are not present in the source data.
- Rewrite technical commits in plain, concise language suitable for testers.

## Output Format
Follow this exact structure with no extra preamble or explanation:

Нова версія вже доступна для тестування: <VERSION> 🚀

Нововведення:
- <short lowercase item 1> <emoji>
- <short lowercase item 2> <emoji>
- <short lowercase item 3> <emoji>

Google Play: https://play.google.com/store/apps/details?id=ua.com.nicom.skyshield

## Style Rules
- Output language: Ukrainian.
- One line per change, concise, with no trailing period.
- Place 1 relevant emoji at the end of each bullet item.
- If there are many changes, group minor fixes into 3–7 clear bullet points.
- Always include the Google Play link at the end of the message.
