# 读一读 OntoG 的输出

[English](samples.md) · [项目首页](../README.zh-CN.md)

这里的履历和天气数据均为虚构。每篇中英文共用同一次选择。将命令中的 `render` 换成 `explain`，便能逐项找到来源。

本页由 [tools/examples.py](../tools/examples.py) 生成。相关资料见[示例](../demo/README.zh-CN.md)和[天气简报](weather.zh-CN.md)。

## 简历

`target/release/ontog-service render demo resume 42`

【模拟简历】陈砚秋 · 浙江绍兴 · 制图师

教育　拾光学院，地图学专业。

早期经历　2018 年毕业后加入城市步行研究室，工作至 2020 年。走访社区图书馆，核对入口位置，整理访谈记录。

现职　2020 年起，在街区档案馆数字部担任制图师。

代表项目　核对老街巷的旧称与现名，把两版街区图叠在一起，为读者编制街巷沿革索引。

专业技能　地理配准、图层校验与地图整饰。

[Sample CV] Yanqiu Chen · Shaoxing, Zhejiang · Cartographer

Education · Cartography, Shiguang College.

Early work · Joined the Urban Walking Lab after graduating in 2018 and stayed until 2020. Visited local libraries, verified entrance locations and organized interview notes.

Current role · Cartographer, Digital Collections, Neighborhood Archive, since 2020.

Selected project · Matched historic street names to current ones, overlaid two editions of a neighborhood map and compiled a street index for readers.

Skills · Georeferencing, layer validation and cartographic layout.

## 城市天气 · 大风降温

`target/release/ontog-service render demo weather 42`

【模拟】绍兴今天北风增强　夜间气温将降至5℃以下

今天（3月2日），浙江省绍兴受冷空气影响，北风加大，白天升温乏力，预计最高气温10℃，夜间最低气温3℃。

昨天，绍兴白天阳光充足，午后气温一度升至21℃。相比之下，今天的最高气温将下降9℃以上。

具体来看，今天白天，绍兴多云，北风4到5级，阵风可达7级，最高气温10℃。夜间多云转晴，北风3级，后半夜逐渐减弱，最低气温3℃。

明天，北风减弱至2级，阳光增多，气温在4℃至13℃之间。

后天，风向转为偏南，最高气温将进一步回升至17℃，最低气温7℃。

今天风大，体感比昨天冷得多。早出晚归可以多带一件防风外套，阳台上的轻小物件也要提前收好。

[Simulated] Cold front in Shaoxing today · Temperatures to fall below 5°C overnight

Shaoxing, Zhejiang · March 2 · A cold front will bring stronger northerly winds and little daytime warming. The daytime high will be 10°C and the overnight low 3°C.

Yesterday was sunny, with temperatures briefly reaching 21°C in the afternoon. Today’s high will be more than 9°C lower.

Today in Shaoxing · Expect cloudy skies and a force 4 to 5 northerly wind, gusting to force 7. The high will be 10°C. Clouds will clear tonight as the force 3 northerly wind eases after midnight. The low will be 3°C.

Tomorrow · Northerly winds will ease to force 2 as sunshine increases. Temperatures will range from 4°C to 13°C.

The day after tomorrow · Winds will turn southerly. The high will climb to 17°C and the low to 7°C.

The wind will make it feel much colder than yesterday. Pack a windproof jacket and bring loose items in from the balcony.

## 城市天气 · 午后阵雨

`target/release/ontog-service render demo weather 19`

【模拟】合肥今天午后阵雨增多　晚高峰出行要带伞

今天（4月6日），安徽省合肥雨水从午后开始增多，傍晚出行可能赶上降雨，预计最高气温16℃，夜间最低气温11℃。

昨天，合肥雨水短暂停歇，午后最高气温达到20℃。今天云雨增多，最高气温将比昨天低3℃以上。

具体来看，今天白天，合肥上午阴天，午后阵雨渐多，偏东风3级，最高气温16℃。夜间阴有阵雨，东南风2到3级，最低气温11℃。

明天，雨势时强时弱，午后气温仅有13℃，夜间最低气温9℃。

后天，阵雨逐渐停歇，下午有望见到阳光，气温在11℃至18℃之间。

今天傍晚到明天还有雨，出门记得带伞。衣物不宜久晾在外，户外活动可安排在后天下午。

[Simulated] Showers in Hefei today · Keep an umbrella handy for the evening commute

Hefei, Anhui · April 6 · Showers will become more frequent this afternoon and could affect the evening commute. The daytime high will be 16°C and the overnight low 11°C.

A break in the rain yesterday allowed temperatures to reach 20°C in the afternoon. With more cloud and rain, today’s high will be at least 3°C lower.

Today in Hefei · The morning will be overcast. Showers will become more frequent this afternoon with a force 3 easterly wind. The high will be 16°C. Tonight will be overcast with showers and a force 2 to 3 southeasterly breeze. The low will be 11°C.

Tomorrow · Rain will vary in intensity. Afternoon temperatures will reach just 13°C, falling to 9°C overnight.

The day after tomorrow · Showers will ease with a chance of afternoon sunshine. Temperatures will range from 11°C to 18°C.

Take an umbrella this evening and tomorrow. Bring laundry indoors and consider the day after tomorrow for outdoor plans.

## 城市天气 · 雨后转晴

`target/release/ontog-service render demo weather 3`

【模拟】芜湖今天雨后转晴　午后适宜晾晒

今天（3月26日），安徽省芜湖雨水将在上午收尾，白天气温随之回升，预计最高气温18℃，夜间最低气温7℃。

昨天，芜湖白天阴雨不断，最高气温止步于13℃，入夜后雨仍未停。今天随着雨带移出，午后会比昨天暖和不少。

具体来看，今天白天，芜湖小雨转多云，午后放晴，西北风2到3级，最高气温18℃。夜间晴间多云，偏西风1到2级，最低气温7℃。

明天，阳光充足，下午有些薄云，气温在10℃至22℃之间。

后天，白天多云，傍晚转阴，最高气温20℃，最低气温12℃。

早晨路面未干，出门要留意脚下。午后回暖，入夜又会转凉，早出晚归不妨带件外套。

[Simulated] Rain clearing in Wuhu today · A dry afternoon for hanging out laundry

Wuhu, Anhui · March 26 · Rain will end this morning and temperatures will rise through the day. The daytime high will be 18°C and the overnight low 7°C.

Skies stayed overcast yesterday and rain persisted into the night. Temperatures reached only 13°C. As the rain moves away, this afternoon will feel much warmer.

Today in Wuhu · Light rain will give way to clouds and then sunshine this afternoon, with a force 2 to 3 northwesterly wind. The high will be 18°C. Mostly clear skies and a force 1 to 2 westerly breeze are expected tonight. The low will be 7°C.

Tomorrow · Expect sunshine and thin afternoon cloud, with temperatures from 10°C to 22°C.

The day after tomorrow · Cloudy skies will turn overcast by dusk, with a high of 20°C and a low of 12°C.

Mind the wet pavement in the morning. The afternoon will be warm but the evening cool, so pack a jacket for the trip home.

## 全国要闻 · 冬季

`target/release/ontog-service render demo weather-national 42`

【模拟天气要闻】辽宁东部和吉林东南部今夜降雪增强　黄淮东部和江淮北部明起降温

今天（1月8日），一股冷空气正向东南方向推进。今夜到明天上午，辽宁东部和吉林东南部将迎来这轮降雪最集中的时段。明天，降温范围将扩大到黄淮东部和江淮北部，部分地区最高气温将下降6到8℃。

降雪重心东移　明天午后雪势减弱

昨天，内蒙古东部率先出现降雪，呼伦贝尔部分地区积雪增厚。今天白天，降雪区逐渐向东扩展。今夜，辽宁东部和吉林东南部部分地区有中到大雪，局地新增积雪可达10厘米。

明天上午，辽宁东部和吉林东南部仍有降雪，午后自西向东逐渐停歇。后天，东北大部转为晴到多云，仅东部山区还有零星小雪。

冷空气继续南下　早晚出行留意气温变化

今天，华北北部多地偏北风增大，阵风可达6级。明天，黄淮东部和江淮北部部分地区最高气温将比今天低6到8℃。这一带的气温将在后天早晨降至本轮过程的最低点。

明早有出行计划的朋友，注意防范积雪、结冰对交通的影响。南下的冷空气还将带来大风，骑车出行要留意横风。

[Simulated national outlook] Snow intensifies tonight in eastern Liaoning and southeastern Jilin as a cold front heads for the eastern Yellow–Huai river basin and the northern Huai–Yangtze region

Today (January 8), cold air is moving southeast. Snow in eastern Liaoning and southeastern Jilin will peak between tonight and tomorrow morning. In parts of the eastern Yellow–Huai river basin and the northern Huai–Yangtze region, daytime highs will drop by 6 to 8°C tomorrow.

Snow shifts east and eases tomorrow afternoon

Snow began in eastern Inner Mongolia yesterday, deepening the snow cover in parts of Hulunbuir. Snow will spread east today. Parts of eastern Liaoning and southeastern Jilin will see moderate to heavy snow tonight, with local accumulations of up to 10 cm.

Snow will continue in eastern Liaoning and southeastern Jilin tomorrow morning and taper off from west to east in the afternoon. The following day, most of northeast China will see sunshine and scattered clouds, with a few flurries in the eastern mountains.

A colder start to the day as the front moves south

Northerly winds will pick up across northern parts of North China today, with gusts reaching force 6. In parts of the eastern Yellow–Huai river basin and the northern Huai–Yangtze region, highs tomorrow will be 6 to 8°C lower than today. The coldest readings there are expected the following morning.

Snow and ice may slow tomorrow morning’s commute. Cyclists should also watch for crosswinds as the front moves south.

## 全国要闻 · 夏季

`target/release/ontog-service render demo weather-national 5`

【模拟天气要闻】湖北东部至安徽南部今明两天雨势较强　江西南部和广东北部高温还将持续

今天（6月24日）至明天，湖北东部至安徽南部部分地区将有大到暴雨，最强降雨集中在今天傍晚到上半夜。与此同时，江西南部和广东北部晴热少雨，部分地区最高气温可达37℃。

主雨带沿江展开　短时强降水需留意

昨天，江汉多地出现阵雨，午后局地伴有雷电。今天，暖湿气流向北输送，雨带逐渐向长江沿线集中。湖北东部至安徽南部部分地区有大雨，局地暴雨，今天傍晚到上半夜最大小时降雨量可达50毫米。

明天，湖北东部至安徽南部仍有较强降雨，午后雨带开始南移。后天，长江以北雨势减弱，江南北部部分地区转为中到大雨。

雨带以南晴热持续　午后注意防暑

今明两天，江西南部和广东北部不少地方午后气温将超过35℃，局地可达37℃。后天，这一带云量逐渐增多，午后暑热略有缓解。

强降雨时段开车要留足车距，不要贸然涉水。晴热地区午后日晒强，外出记得带水、遮阳。

[Simulated national outlook] Heavy rain in the corridor from eastern Hubei to southern Anhui as heat persists in southern Jiangxi and northern Guangdong

Today (June 24) and tomorrow, heavy rain will affect parts of the corridor from eastern Hubei to southern Anhui, peaking this evening and early tonight. Meanwhile, southern Jiangxi and northern Guangdong will stay hot and mostly dry, with local highs of 37°C.

Intense showers along the Yangtze

Showers crossed the Jianghan Plain yesterday, with isolated thunderstorms in the afternoon. Moist air moving north today will concentrate rainfall along the Yangtze. Parts of the corridor from eastern Hubei to southern Anhui will see heavy to torrential rain, with up to 50 mm in one hour this evening and early tonight.

Heavy rain will persist in the corridor from eastern Hubei to southern Anhui tomorrow before shifting south in the afternoon. The following day, rain will ease north of the Yangtze, while some areas immediately to the south will see moderate to heavy rain.

Hot afternoons south of the rain band

Afternoon temperatures across much of southern Jiangxi and northern Guangdong will exceed 35°C today and tomorrow, reaching 37°C in places. More cloud will bring some relief the following afternoon.

Leave extra stopping distance in heavy rain and avoid driving through floodwater. In sunny areas, take water and seek shade in the afternoon.
