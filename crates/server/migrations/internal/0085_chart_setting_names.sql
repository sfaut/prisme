-- Settings of the charts under the names of Abscisse v0.1.0
-- (docs/ideas/ABSCISSE-NAMES.md): the values changed in the preferences, in
-- the result tabs and in the cells of the notebooks take their new names and
-- their new choices, so that every chart is drawn as before.

-- New names of a setting: several where one setting served several kinds.
CREATE TEMPORARY TABLE chart_names (
    former TEXT NOT NULL,
    name TEXT NOT NULL,
    PRIMARY KEY (former, name)
);

INSERT INTO chart_names (former, name) VALUES
    ('absent', 'line.missing'),
    ('absent', 'radar.missing'),
    ('area', 'line.area'),
    ('areaOpacity', 'line.areaOpacity'),
    ('areaOpacity', 'radar.areaOpacity'),
    ('axes.x.labels.maxSize', 'axes.x.labels.maxLength'),
    ('axes.y.zero', 'axes.y.fromZero'),
    ('bar.radius', 'bar.cornerRadius'),
    ('bar.radius', 'funnel.cornerRadius'),
    ('flows.bend', 'sankey.bend'),
    ('flows.gap', 'sankey.gap'),
    ('flows.nodeGap', 'sankey.nodeGap'),
    ('flows.nodeWidth', 'sankey.nodeWidth'),
    ('flows.opacity', 'sankey.opacity'),
    ('flows.outline', 'sankey.border'),
    ('gauge.bands', 'gauge.zones'),
    ('gauge.round', 'gauge.rounded'),
    ('gauge.width', 'gauge.thickness'),
    ('heat.color', 'heatmap.color'),
    ('heat.figures', 'heatmap.figures'),
    ('heat.gap', 'heatmap.gap'),
    ('heat.max', 'heatmap.max'),
    ('heat.middle', 'heatmap.midpoint'),
    ('heat.min', 'heatmap.min'),
    ('heat.radius', 'heatmap.cornerRadius'),
    ('heat.scale', 'heatmap.diverging'),
    ('heat.shape', 'heatmap.shape'),
    ('heat.steps', 'heatmap.shades'),
    ('heat.stretch', 'heatmap.stretched'),
    ('heat.under', 'heatmap.colorBelow'),
    ('histogram.classes', 'histogram.count'),
    ('legend.single', 'legend.singleSeries'),
    ('legible', 'crowdedAbove'),
    ('line.points', 'line.points'),
    ('line.points', 'radar.points'),
    ('line.width', 'line.width'),
    ('line.width', 'radar.width'),
    ('order', 'seriesOrder'),
    ('pie.content', 'pie.labelContent'),
    ('pie.others.count', 'pie.others.maxSlices'),
    ('pie.others.share', 'pie.others.minShare'),
    ('ranks.bend', 'ranking.bend'),
    ('ranks.fade', 'ranking.faded'),
    ('ranks.gap', 'ranking.difference'),
    ('ranks.names', 'ranking.names'),
    ('ranks.top', 'ranking.maxRanks'),
    ('ranks.width', 'ranking.width'),
    ('subtitle.size', 'subtitle.fontSize'),
    ('title.size', 'title.fontSize'),
    ('tooltip.order', 'tooltip.sort'),
    ('tooltip.tone', 'tooltip.background'),
    ('units.across', 'unit.partsPerRow'),
    ('units.columns', 'unit.marksPerRow'),
    ('units.count', 'unit.by'),
    ('units.each', 'unit.perMark'),
    ('units.fill', 'unit.fill'),
    ('units.gap', 'unit.gap'),
    ('units.hole', 'unit.hole'),
    ('units.layout', 'unit.layout'),
    ('units.layout.path', 'unit.layout.path'),
    ('units.layout.size', 'unit.layout.size'),
    ('units.mark', 'unit.shape'),
    ('units.mark.image', 'unit.shape.image'),
    ('units.mark.path', 'unit.shape.path'),
    ('units.mark.size', 'unit.shape.size'),
    ('units.mark.tint', 'unit.shape.tinted'),
    ('units.most', 'unit.maxMarks'),
    ('units.names', 'unit.names'),
    ('units.neck', 'unit.neckWidth'),
    ('units.rows', 'unit.rows'),
    ('units.sweep', 'unit.sweep'),
    ('units.total', 'unit.marks'),
    ('units.tube', 'unit.neckHeight'),
    ('units.turn', 'unit.rotation'),
    ('units.whole', 'unit.whole');

-- New choices of a setting, by its new name.
CREATE TEMPORARY TABLE chart_choices (
    name TEXT NOT NULL,
    former TEXT NOT NULL,
    choice TEXT NOT NULL,
    PRIMARY KEY (name, former)
);

INSERT INTO chart_choices (name, former, choice) VALUES
    ('kind', 'lines', 'line'),
    ('kind', 'bars', 'bar'),
    ('kind', 'flows', 'sankey'),
    ('kind', 'ranks', 'ranking'),
    ('kind', 'units', 'unit'),
    ('sort', 'given', 'data'),
    ('stack', 'values', 'value'),
    ('stack', 'shares', 'share'),
    ('grouping', 'half', 'half-year'),
    ('grouping', 'part:monthday', 'part:day-of-month'),
    ('grouping', 'part:weekday', 'part:day-of-week'),
    ('unit.layout', 'half', 'half-circle'),
    ('heatmap.diverging', 'one', 'never'),
    ('heatmap.diverging', 'two', 'always'),
    ('tooltip.trigger', 'group', 'x'),
    ('tooltip.background', 'surface', 'page');

-- Values of every chart saved, whatever holds it. A cell without a display
-- holds an empty text.
CREATE TEMPORARY TABLE chart_values AS
SELECT 'users' AS holder, id, charts -> '$.values' AS settings FROM users
UNION ALL
SELECT 'result_tabs', id, chart -> '$.values' FROM result_tabs
UNION ALL
SELECT 'notebook_cells', id, nullif(display, '') -> '$.chart.values' FROM notebook_cells;

DELETE FROM chart_values WHERE settings IS NULL OR settings = '{}';

-- `->` gives each value as it is written: a switch stays `true`, which
-- `json_each` alone reads as 1.
UPDATE chart_values SET settings = (
    SELECT '{' || group_concat(
        json_quote(coalesce(chart_names.name, setting.key)) || ':'
        || coalesce('"' || chart_choices.choice || '"', settings -> setting.fullkey)
    ) || '}'
    FROM json_each(settings) AS setting
    LEFT JOIN chart_names ON chart_names.former = setting.key
    LEFT JOIN chart_choices
        ON chart_choices.name = coalesce(chart_names.name, setting.key)
        AND chart_choices.former = setting.atom
);

UPDATE users SET charts = json_set(charts, '$.values', json(chart_values.settings))
FROM chart_values
WHERE chart_values.holder = 'users' AND chart_values.id = users.id;

UPDATE result_tabs SET chart = json_set(chart, '$.values', json(chart_values.settings))
FROM chart_values
WHERE chart_values.holder = 'result_tabs' AND chart_values.id = result_tabs.id;

UPDATE notebook_cells
SET display = json_set(display, '$.chart.values', json(chart_values.settings))
FROM chart_values
WHERE chart_values.holder = 'notebook_cells' AND chart_values.id = notebook_cells.id;

DROP TABLE chart_values;
DROP TABLE chart_choices;
DROP TABLE chart_names;
