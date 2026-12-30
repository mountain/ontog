# From a place name to a bilingual weather report

[简体中文](README.md) · [Project home](../README.en.md) · [Template guide](../docs/templates.en.md) · [Six samples](../docs/samples.en.md)

The `demo/` directory contains small examples you can read, edit and run with the engine. The standard library is maintained separately in `ontog-stdlib`. Everything needed for these examples is in this repository.

Each record takes two lines, Chinese first and English second. Leave a blank line between records. A plain `.txt` file contains either entries or templates with slots. Each record is one possible choice. Subdirectories help organize the files. Table and template names must be unique across the entire directory you load. Load all of `demo/` so the CV and weather report can share the same place names.

**All personal histories and weather reports are fictional.** Names, schools and jobs are examples. Dates, temperatures, winds and trends come from sample tables. The demo has no live weather feed.

Run these commands from the repository root.

~~~sh
cargo build --release --locked --workspace
target/release/ontog-service render demo resume 42
target/release/ontog-service render demo resume-short 42
target/release/ontog-service explain demo weather 42
target/release/ontog-service render demo weather-short 42
target/release/ontog-service render demo weather-national 42
~~~

Each pair in an `.article` file is one paragraph. All paragraphs share the same bindings and keep their original order. On load, OntoG joins them with the full-width character `｜`. The `render` command displays a blank line at each separator. The `explain` command also lists the source file and line for each choice. For exact reverse lookup, use the strings returned by `draw`, keeping all separators and spaces intact.

## Which Suzhou?

[place.txt](place/place.txt) contains one pair of templates.

~~~text
{province:p}{{p}-city:c}
{{p}-city:c}, {province:p}
~~~

If [province.txt](place/province.txt) yields 安徽 and Anhui, OntoG picks a city from [anhui-city.txt](place/anhui-city.txt). The two lines put the words in different orders. They share one choice of province (`p`) and one choice of city (`c`).

~~~sh
target/release/ontog-service related demo city en Suzhou province
target/release/ontog-service reverse demo place en 'Suzhou, Anhui'
~~~

The first command returns both Jiangsu and Anhui. The second gives the full place name, so only 安徽宿州 matches. Replacing Anhui with Jiangsu gives 江苏苏州.

## How a CV stays consistent

The [CV](resume/resume.article) opens with a job title. The school and major appear later under education. Here is the [short version](resume/resume-short.article) with seed 42.

> [Sample CV] Yanqiu Chen · Shaoxing, Zhejiang · Cartographer
>
> Education · Cartography, Shiguang College.

Before choosing “Cartographer”, the engine binds `{school:school}` to Shiguang College. This selects the school's [table of majors](resume/shiguang-college-major.txt). Choosing Cartography then determines which three tables to use.

| Slot | Selected table | Where the choice appears |
|---|---|---|
| `{{degree}-role:job}` | [Job title](resume/shiguang-college-cartography-role.txt) | The heading and current role use the same title |
| `{{degree}-project:work}` | [Project](resume/shiguang-college-cartography-project.txt) | A description of the work |
| `{{degree}-skill:tools}` | [Skills](resume/shiguang-college-cartography-skill.txt) | Skills associated with this major |

Graduation year selects another table. In this demo, a 2018 graduate can change jobs in [2020 or 2021](resume/2018-transition.txt). The previous job's end date and the current job's start date share `{{grad}-transition:move}`. Edit the connections between schools, majors and occupations to describe other careers.

## From one weather event to a city report

The [city brief](weather/weather-short.article) contains a headline and a lead. The [full report](weather/weather.article) adds five paragraphs covering yesterday's conditions, today's daytime and overnight forecast, tomorrow, the day after and practical advice. Both versions use the city in the headline and add the province in the lead.

One [weather event](weather/sky.txt) guides the whole story. Try these seeds to explore all three cases.

| Seed | Event | Tables to inspect |
|---:|---|---|
| 3 | Rain clearing | [Yesterday's rain](weather/rain-clearing-observed.txt) and [today's wind and cloud cover](weather/rain-clearing-day.txt) |
| 42 | Cold front | [Yesterday's high](weather/cold-front-observed.txt), [today's high](weather/cold-front-high.txt) and [temperature drop](weather/cold-front-contrast.txt) |
| 19 | Afternoon showers | [Tomorrow](weather/showers-tomorrow.txt), [the day after](weather/showers-later.txt) and [travel advice](weather/showers-advice.txt) |

For the cold front, yesterday's high is 20.3°C or 21°C and today's is 10°C or 11°C. Even the smallest drop is 9.3°C, so every combination agrees with “more than 9°C lower”. The author ensures this by choosing the entries carefully. The engine enforces a different constraint through `{{process}-high:hi}`. If the lead says 10°C, the daytime forecast must also say 10°C. When you edit numbers, check the comparison and the outlook together.

The [national outlook](national/weather-national.txt) selects one of two articles. The [winter report](national/winter-outlook.article) covers snow and falling temperatures. The [summer report](national/summer-outlook.article) covers heavy rain and heat. Locations, intensities and time periods recur across the headline, lead and regional forecasts. See [Writing a weather report](../docs/weather.en.md) for a closer look.

## Add a paragraph

Create `profile.article` in [demo/resume](resume/). These two pairs reuse the entire short CV and add a paragraph about fieldwork.

~~~text
{resume-short:profile}
{resume-short:profile}

实地工作　{fieldwork:visit}
Fieldwork · {fieldwork:visit}
~~~

Run `target/release/ontog-service render demo profile 42`. The new outer template can change the order of the draws. Even with seed 42, the short CV inside it may describe a different person. The fieldwork entry is independent of the major. Each nested template has its own scope. To reuse the same major, put the reference in the template that declares `degree`, as the full CV does.

For both the CV and the city report, using the same seed gives a short version that matches the first two paragraphs of the long one. Both templates deliberately make their opening choices in the same order. Reordering records, adding an alternative or moving slots can change the result. Run `cargo test --release --locked --test demo` to check bilingual round trips, ambiguous place names, short and long versions, dates and temperature trends. The tests also change one occurrence of a job title or temperature to verify that reverse lookup rejects inconsistent text.
