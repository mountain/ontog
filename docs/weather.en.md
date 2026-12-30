# Writing a weather report

[简体中文](weather.md) · [Project home](../README.en.md) · [Demo guide](../demo/README.en.md) · [Six samples](samples.en.md)

The [bundled demo](../demo/README.en.md) uses the same city weather data to generate a two-paragraph brief and a seven-paragraph report. Two national stories show how to cover several regions in one article. The templates follow the structure of [China Weather news](https://news.weather.com.cn/). The project supplies its own text and simulated data. “Today” and “tomorrow” are relative to the date in the story. The demo has no live observations or forecasting model.

## Trace a headline back to its sources

> [Simulated] Cold front in Shaoxing today · Temperatures to fall below 5°C overnight

Compare this headline with the [first paragraph of the city template](../demo/weather/weather.article).

~~~text
【模拟】{{p}-city:c}今天{sky:process}　{{process}-impact:hook}
[Simulated] {sky:process} in {{p}-city:c} today · {{process}-impact:hook}
~~~

The headline uses `p` before the province binding `{province:p}` appears in the second paragraph. The solver first binds the province to Zhejiang so it can pick Shaoxing from [zhejiang-city](../demo/place/zhejiang-city.txt). The slot `process` identifies a weather event. When it takes the pair 北风增强 and Cold front, the English value gives the prefix `cold-front`. This prefix selects the tables for the rest of the headline, the day and night forecasts, temperatures and impacts.

| Part of the report | What the reader needs | Tables for this event |
|---|---|---|
| Headline and lead | When, where and what is changing | [Event](../demo/weather/sky.txt), [impact](../demo/weather/cold-front-impact.txt), [date](../demo/weather/cold-front-date.txt) |
| Yesterday | How much has changed | [Simulated observations](../demo/weather/cold-front-observed.txt), [comparison](../demo/weather/cold-front-contrast.txt) |
| Day and night | Cloud cover, wind direction and strength, highs and lows | [Day](../demo/weather/cold-front-day.txt), [night](../demo/weather/cold-front-night.txt), [high](../demo/weather/cold-front-high.txt), [low](../demo/weather/cold-front-low.txt) |
| Outlook | When conditions will change again | [Tomorrow](../demo/weather/cold-front-tomorrow.txt), [the day after](../demo/weather/cold-front-later.txt) |
| Advice | How the changes affect travel and everyday life | [Advice](../demo/weather/cold-front-advice.txt) |

After following the [build instructions](../demo/README.en.md), run these commands from the repository root.

~~~sh
target/release/ontog-service render demo weather-short 42
target/release/ontog-service explain demo weather 42
target/release/ontog-service related demo sky zh 北风增强 high
~~~

The first command shows just the headline and lead. The second prints the long version and traces its choices to the tables. The third lists both possible highs, 10 and 11. The lead and the detailed forecast use the same slot, `{{process}-high:hi}`, so the engine chooses only once. Change 10 to 11 in the lead alone and reverse lookup finds no match for the article, even though both values are in the table.

**Where do the constraints come from?** A shared binding keeps repeated values identical. The author chooses which values guarantee a drop of more than 9°C. Yesterday's high is at least 20.3°C and today's is at most 11°C, so the smallest possible drop is 9.3°C. To allow warmer days, revise the comparison or split this event into more specific cases. The [consistency tests](../tests/demo.rs) are a good place to check new constraints.

## Cover several regions

The national examples share one [table of story choices](../demo/national/weather-national.txt). The author chooses which events belong in each story. The template then varies regions, timing and intensity within that scenario. Each article has eight paragraphs, including a headline, a lead, two subheadings with their regional forecasts and a closing travel tip.

| Seed | Story | What stays consistent across paragraphs |
|---:|---|---|
| 42 | [Winter snow and cooling](../demo/national/winter-outlook.article) | The headline, lead and two days of forecasts name the same snow region. The lead and the temperature section give the same drop. |
| 5 | [Summer rain and heat](../demo/national/summer-outlook.article) | The main rain band and the period of peak rainfall each have a binding. The heat affects a different set of places. The lead and the heat section share the local high. |

~~~sh
target/release/ontog-service render demo weather-national 42
target/release/ontog-service render demo weather-national 5
~~~

[Read the full stories](samples.en.md). To introduce a new topic, write another `.article` file with one pair of lines per paragraph and add a pair of references to `weather-national.txt`. Terms such as “rain band” and “cold wave” stay in the tables and templates.

## Editorial references and data sources

- [City forecast](https://news.weather.com.cn/2026/12/4914805.shtml) uses yesterday's observations to introduce a change, then follows the forecast day by day, separating daytime and overnight conditions.
- [Regional report](https://news.weather.com.cn/2026/12/4915202.shtml) distinguishes levels of intensity across the region and explains the impact on individual cities.
- [National outlook](https://news.weather.com.cn/2026/12/4914532.shtml) gives precipitation and temperature changes their own sections, each in chronological order.

The templates neither fetch nor republish those articles. They make no claim of authorship by China Weather. The project's MIT license covers only the project's own material. For a real forecast, keep the issue time, locations, observations and predictions from one bulletin together with their source, then pass them to the relevant template. The random choices here are for simulation and testing only.
