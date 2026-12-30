# Noorify: Market & Competitor Analysis

| | |
|---|---|
| **Version** | 0.1 (Draft) |
| **Date** | 27 Nov 2026 |
| **Author** | _your name_ |

> **Note:** Competitor features and pricing are based on publicly known information and may have changed. Check each app's store page before publishing this report.

---

## 1. Executive summary
Muslim lifestyle apps and period-tracking apps are both large, established markets, but **they have developed separately**. Prayer apps ignore menstruation, even though it directly affects whether a woman prays or fasts. Period trackers ignore religious practice entirely. As a result, Muslim women track qada' (replacement days) by hand, in notes or spreadsheets.

**Noorify's opportunity:** be the first app that **links ibadah tracking with cycle tracking**, with AI that answers religious questions **with cited sources**.

---

## 2. Market overview
- **Muslim population:** ~2 billion worldwide; ~20 million in Malaysia and ~240 million in Indonesia (the core regional market).
- **Muslim lifestyle apps:** apps like Muslim Pro report tens of millions of downloads, which shows strong demand for prayer times and Quran apps.
- **Period tracking (femtech):** Flo and Clue each have tens of millions of users, so this is a proven category.
- **Trends:**
  - Young Muslims are digital-first and comfortable using apps for their religious practice
  - Privacy concerns about health data have grown since 2022 (following data-sharing controversies involving period apps)
  - AI assistants are becoming normal in everyday apps
  - Interest in "halal-conscious" and faith-aligned products is growing

---

## 3. Competitor analysis

### 3.1 Direct and indirect competitors
| App | Type | Strengths | Weaknesses |
|---|---|---|---|
| **Muslim Pro** | Muslim lifestyle | Brand recognition, prayer times, Quran, qiblat | Many ads, history of privacy controversy, **no period or qada' link** |
| **Pillars** | Prayer times | Clean, privacy-focused, no ads | Prayer only, no tracking beyond salah |
| **Athan (IslamicFinder)** | Prayer times | Accurate times, large user base | Dated UI, ads |
| **Solat JAKIM / e-Solat** | Official MY prayer times | Officially accurate for Malaysia | Basic features only, no tracking |
| **Flo** | Period tracker | Strong predictions, AI health insights | No religious context, past privacy concerns |
| **Clue** | Period tracker | Science-based, privacy-focused | No religious context |
| **Muslimah-focused period apps** (e.g. "Haid tracker" apps) | Niche | Understand haid/istihadah rules | Usually basic, inconsistent UX, little or no AI |
| **ChatGPT / general AI** | AI assistant | Answers anything | **No citations, may hallucinate fiqh**, not aware of madhhab or local rulings |

### 3.2 Feature comparison
| Feature | Muslim Pro | Pillars | Flo | Haid apps | **Noorify** |
|---|:-:|:-:|:-:|:-:|:-:|
| Prayer times & reminders | ✅ | ✅ | ❌ | ⚠️ | ✅ |
| Prayer tracking / streaks | ⚠️ | ✅ | ❌ | ❌ | ✅ |
| Puasa tracker | ⚠️ | ❌ | ❌ | ⚠️ | ✅ |
| Period tracker | ❌ | ❌ | ✅ | ✅ | ✅ (optional) |
| **Auto qada' from period days** | ❌ | ❌ | ❌ | ⚠️ | ✅ |
| AI cycle forecasting | ❌ | ❌ | ✅ | ❌ | ✅ |
| **AI fiqh assistant with citations** | ❌ | ❌ | ❌ | ❌ | ✅ |
| Plain-language logging | ❌ | ❌ | ❌ | ❌ | ✅ |
| Ad-free & privacy-first | ❌ | ✅ | ⚠️ | ⚠️ | ✅ |
| Malaysian context (JAKIM zones, BM) | ⚠️ | ❌ | ❌ | ⚠️ | ✅ |

✅ = yes · ⚠️ = partial/basic · ❌ = no

---

## 4. SWOT analysis (Noorify)
| **Strengths** | **Weaknesses** |
|---|---|
| Unique link between period and qada' tracking | Solo developer, limited time |
| AI answers with cited sources | No brand recognition yet |
| Privacy-first, no ads | Religious content needs careful review |
| Designed for Malaysian users (JAKIM zones, BM) | Web app (PWA) has more limited notifications on iOS |

| **Opportunities** | **Threats** |
|---|---|
| Underserved Muslimah market | Big apps (Muslim Pro) could copy the feature |
| Ramadan brings a yearly spike in users | A wrong AI answer could damage trust |
| Expand to Indonesia and Brunei | Privacy regulations (PDPA 2010 in Malaysia) |
| Partnerships with mosques or ustazah | AI API costs as usage grows |

---

## 5. Target user segments
1. **Primary:** Muslim women aged 18–35 in Malaysia who are digitally active and track their period and qada'
2. **Secondary:** Young Muslims of any gender who want help with prayer consistency
3. **Tertiary:** Older users who want simple, reliable prayer times in BM

---

## 6. Unique value proposition
> **"Noorify: your ibadah and your cycle, in one place. Qada' tracked automatically, questions answered with sources."**

What sets it apart:
1. **Linked tracking:** period days → qada' calculated automatically
2. **Trustworthy AI:** RAG with citations, aware of madhhab, never issues fatwas
3. **Privacy by design:** no ads, and no sharing or selling of data

---

## 7. Monetisation (future, optional)
- Free core app, kept free for ibadah features
- Optional "Noorify+": advanced AI insights, themes
- Donation or "support the developer" model
- **No ads and no selling of data**, which is part of how the brand earns trust

---

## 8. Conclusion & recommendations
- The **market gap is real**: no major app connects menstruation with religious obligations.
- Focus the MVP on the **core link** (solat + puasa + period → qada') and the **AI assistant with citations**.
- Make **privacy** and **accuracy** visible as selling points.
- Launch before **Ramadan** to get the most attention and early users.

## 9. Next steps
- Validate demand: a short Google Form survey (20–30 Muslimah respondents)
- Interview 3–5 target users
- Move on to `02-system-design.md`
