# Noorify: Software Requirements Specification (SRS)

| | |
|---|---|
| **Version** | 0.1 (Draft) |
| **Date** | 26 Nov 2026 |
| **Author** | _your name_ |
| **Status** | In review |

---

## 1. Introduction

### 1.1 Purpose
Noorify is an AI-powered web app (installable on phones as a PWA) that helps Muslims track their daily ibadah (solat, puasa, zikir, Quran, sedekah) and, optionally, their menstrual cycle. Its main idea is linking the two: days missed because of a period automatically become qada' (replacement) entries.

### 1.2 Problem statement
Users currently juggle several separate apps (a prayer times app, a period tracker, notes for qada'). None of them link period days to missed solat and puasa, and religious questions get answered by unreliable sources found through random Googling.

### 1.3 Scope
**In scope (MVP):** accounts, solat, puasa, qada', period tracker, zikir, Quran progress, sedekah log, AI assistant, cycle forecasting, plain-language logging.
**Out of scope:** payments/donations, social or community features, a native mobile app, giving fatwas.

### 1.4 Target users (personas)
| Persona | Description | Main needs |
|---|---|---|
| **Aisyah, 23, student** | Muslimah who tracks her period and qada' manually | Automatic qada' counting, cycle prediction |
| **Hakim, 27, working adult** | Busy and forgets prayers at work | Prayer reminders, streaks |
| **Mak Cik Rohani, 55** | Not very tech-savvy | Simple interface, large text, Malay language |

### 1.5 Definitions
- **Solat**: the 5 daily prayers · **Puasa**: fasting · **Qada'**: replacing missed worship
- **Haid**: menstruation · **Zon JAKIM**: official Malaysian prayer-time zone
- **RAG**: Retrieval-Augmented Generation (AI answers grounded in documents it looks up)

---

## 2. Functional requirements

Priority uses **MoSCoW**: **M**ust · **S**hould · **C**ould · **W**on't (this version)

### 2.1 Account and profile (AUTH)
| ID | Requirement | Priority |
|---|---|---|
| AUTH-01 | User can sign up and log in with email or Google | M |
| AUTH-02 | User can set their prayer zone or location | M |
| AUTH-03 | User can turn the period features on or off | M |
| AUTH-04 | User can choose a language (English / Bahasa Melayu) | S |
| AUTH-05 | User can export all their data (JSON/CSV) | M |
| AUTH-06 | User can permanently delete their account and data | M |

### 2.2 Solat (SOL)
| ID | Requirement | Priority |
|---|---|---|
| SOL-01 | Show today's 5 prayer times for the user's zone | M |
| SOL-02 | Show a countdown to the next prayer | M |
| SOL-03 | User can mark each prayer as done, late or missed | M |
| SOL-04 | Send a push notification at each prayer time | S |
| SOL-05 | Show the prayer streak and weekly completion % | S |
| SOL-06 | Qiblat compass | C |

### 2.3 Puasa and qada' (FAST)
| ID | Requirement | Priority |
|---|---|---|
| FAST-01 | User can log fasts (Ramadan, sunnah, qada', nazar) | M |
| FAST-02 | Ramadan days missed during a period automatically create qada' puasa entries | M |
| FAST-03 | Show remaining qada' balance (solat + puasa) | M |
| FAST-04 | Remind the user about sunnah fasts (Mon/Thu, Ayyamul Bidh) | C |

### 2.4 Period tracker (PER), optional module
| ID | Requirement | Priority |
|---|---|---|
| PER-01 | User can log period start and end dates | M |
| PER-02 | User can log symptoms, flow and mood | S |
| PER-03 | Calendar view of past and predicted cycles | M |
| PER-04 | While a period is active, solat logging is paused automatically | M |
| PER-05 | Handle istihadah (bleeding beyond the 15-day maximum) with a warning | S |

### 2.5 Ibadah extras (EXT)
| ID | Requirement | Priority |
|---|---|---|
| EXT-01 | Digital zikir counter with presets (Subhanallah, etc.) | S |
| EXT-02 | Quran reading progress (juz/page) | S |
| EXT-03 | Personal sedekah log (amount, recipient, date) | S |
| EXT-04 | Dashboard with a weekly summary | M |

### 2.6 AI features (AI)
| ID | Requirement | Priority |
|---|---|---|
| AI-01 | **AI assistant** answers fiqh questions using RAG over trusted sources, **with citations** | M |
| AI-02 | AI declines to issue fatwas and adds a disclaimer to every religious answer | M |
| AI-03 | **Cycle forecasting** predicts the next period with a confidence range | M |
| AI-04 | **Plain-language logging**: e.g. "period started today, cramps" is turned into structured logs | S |
| AI-05 | **Qada' planner** suggests a replacement schedule that works around predicted periods | S |
| AI-06 | **Weekly AI reflection** summarises consistency and trends | C |
| AI-07 | An evaluation test set measures assistant accuracy | S |

---

## 3. Non-functional requirements

| ID | Category | Requirement |
|---|---|---|
| NFR-01 | **Privacy** | Health data is encrypted in transit (HTTPS) and at rest; row-level security ensures users can only access their own data |
| NFR-02 | **Privacy** | Period data is never sent to the AI without the user's consent |
| NFR-03 | **Performance** | Pages load in under 2 s on 4G; AI responses start streaming within 3 s |
| NFR-04 | **Availability** | Prayer times still work offline (cached for 30 days) |
| NFR-05 | **Usability** | Mobile-first, follows WCAG 2.1 AA accessibility guidelines, has dark mode |
| NFR-06 | **Cost** | Runs on free tiers (Vercel, Supabase, Gemini) for up to ~500 users |
| NFR-07 | **Security** | AI endpoints are rate-limited (e.g. 30 requests/user/day) |
| NFR-08 | **Maintainability** | TypeScript strict mode, unit tests for core logic, CI on every pull request |
| NFR-09 | **Accuracy** | Prayer times match JAKIM e-Solat to within 1 minute |

---

## 4. Constraints and assumptions
- Prayer time data comes from **JAKIM e-Solat**, with the **Aladhan API** as a fallback.
- AI model: **Google Gemini** (free tier), with **pgvector** for RAG.
- Religious rulings follow the **Syafi'i madhhab** (most common in Malaysia) by default.
- The developer works part-time (~10 hrs/week) during an internship.

## 5. Risks
| Risk | Impact | Mitigation |
|---|---|---|
| AI gives a wrong religious answer | High | RAG with citations, a disclaimer, refusing out-of-scope questions, an evaluation set |
| Health data leak | High | Row-level security, encryption, minimal data collection |
| Prayer time API goes down | Medium | Fallback API + offline cache |
| Scope creep | Medium | Stick to MoSCoW; ship the Musts first |

---

## 6. User stories (sample)
- *As Aisyah, I want my missed Ramadan days to become qada' automatically, so I don't have to count them manually.*
- *As Hakim, I want a reminder at each prayer time, so I don't miss Asar at work.*
- *As a user, I want to ask "can I fast if my period ended after Subuh?" and get an answer with sources I can trust.*

## 7. Next documents
1. `02-system-design.md`: architecture, tech stack, ERD, API design
2. `03-ui-wireframes.md`: screens and user flows
3. `04-test-plan.md`
