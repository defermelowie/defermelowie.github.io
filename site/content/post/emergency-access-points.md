+++
title = "Emergency access points in Limburg"
date = "2026-12-31"
[taxonomies]
tags = ["openstreetmap", "gis"]
+++

Emergency access points are places with a unique code that tells emergency services where to find you, for example in a forest.
This page compares the [official list](https://crisis-limburg.be/reddingspunten/) for Belgian Limburg with the current data in [OpenStreetMap](https://www.openstreetmap.org).
A code links to the matching element in OpenStreetMap, if there is one.
The details of a point show its sign and a map of both positions, with a circle of 50 m around the official one.
The sign is drawn from the official list, so the real one may differ.
Points that are more than 50 m apart are marked as `too far`.

> [!IMPORTANT]
> **This comparison is meant to identify survey targets**: points that are worth visiting to check the sign and its position.
> Don't copy codes or coordinates from the official list into OpenStreetMap, since its [terms of use](https://crisis-limburg.be/disclaimer/) only allow personal use.

<p id="poi-status" role="status">Loading data from OpenStreetMap&hellip;</p>

<div id="poi-table" style="overflow-x: auto"></div>

OpenStreetMap data is © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), available under the ODbL.

<!-- End of content -->

<template id="poi-sign">
{{ rescue_sign(code="", lat=0, lon=0, width=227) }}
</template>

<style>
    /* The theme rounds all images, which leaves gaps between map tiles */
    #poi-table .leaflet-tile { border-radius: 0; }
</style>

<script type="module">
    const OVERPASS_URL = 'https://overpass-api.de/api/interpreter';

    let wasm; // Module that compares the points, set once it is loaded

    const statusContainer = document.getElementById('poi-status');
    const tableContainer = document.getElementById('poi-table');

    /** Fetch the current OpenStreetMap data as text */
    async function fetchOsm(query) {
        const response = await fetch(OVERPASS_URL, {
            method: 'POST',
            body: new URLSearchParams({ data: query }),
        });
        if (response.status === 429 || response.status === 504) {
            throw new Error('the Overpass server is busy, try again in a minute');
        }
        if (!response.ok) {
            throw new Error(`the Overpass server returned status ${response.status}`);
        }
        return response.text();
    }

    /** The code of a point, as a link if the point exists in OpenStreetMap */
    function nameOf(row) {
        const name = row.official_ref || row.osm_ref || '(no code)';
        if (row.osm_url === null) {
            return name;
        }
        const link = document.createElement('a');
        link.href = row.osm_url;
        link.textContent = name;
        return link;
    }

    const OFFICIAL_COLOR = '#e41a1c';
    const OSM_COLOR = '#377eb8';
    const MAX_DISTANCE_M = 50; // Further apart is `too far`, same as in `issues.rs`

    let leaflet;       // Promise, set when the first map is opened
    let detail = null; // The details that are currently open

    /** Load Leaflet on first use */
    function loadLeaflet() {
        leaflet ??= Promise.all([
            import('/leaflet/leaflet.js'), // Sets `window.L`
            new Promise((resolve, reject) => {
                const link = document.createElement('link');
                link.rel = 'stylesheet';
                link.href = '/leaflet/leaflet.css';
                link.onload = resolve;
                link.onerror = () => reject(new Error('could not load the map style'));
                document.head.appendChild(link);
            }),
        ]).then(() => window.L);
        return leaflet;
    }

    /** Draw both positions, and a circle around the official one that shows the `too far` threshold */
    function drawMap(L, container, row) {
        const official = row.official_lat === null ? null : L.latLng(row.official_lat, row.official_lon);
        const osm = row.osm_lat === null ? null : L.latLng(row.osm_lat, row.osm_lon);
        // Leave a margin of 10% around the circle or the OSM point, whichever is further
        const viewRadius = 1.1 * Math.max(row.distance_m ?? 0, MAX_DISTANCE_M);

        const map = L.map(container, { scrollWheelZoom: false });
        map.fitBounds((official ?? osm).toBounds(2 * viewRadius)); // `toBounds` takes the full width
        L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
            maxZoom: 19,
            attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors',
        }).addTo(map);

        if (official) {
            L.circle(official, { radius: MAX_DISTANCE_M, color: OFFICIAL_COLOR, weight: 1, fillOpacity: 0.05, interactive: false }).addTo(map);
        }
        for (const [position, color] of [[official, OFFICIAL_COLOR], [osm, OSM_COLOR]]) {
            if (position) {
                L.circleMarker(position, { radius: 7, color, fillOpacity: 0.6, interactive: false }).addTo(map);
            }
        }
        return map;
    }

    /** Format decimal degrees like on the signs, e.g. 51° 7' 2" */
    function toDms(degrees) {
        const seconds = Math.round(degrees * 3600);
        return `${Math.floor(seconds / 3600)}° ${Math.floor(seconds / 60) % 60}' ${seconds % 60}"`;
    }

    /** The sign of a point, with the official code and position if there are any */
    function drawSign(row) {
        const sign = document.getElementById('poi-sign').content.querySelector('svg').cloneNode(true);
        const code = row.official_ref || row.osm_ref || '';
        sign.setAttribute('aria-label', `Sign of rescue point ${code}`);
        sign.querySelector('.sign-code').textContent = code;

        const lat = toDms(row.official_lat ?? row.osm_lat);
        const lon = toDms(row.official_lon ?? row.osm_lon);
        sign.querySelector('.sign-lat').textContent = lat;
        sign.querySelector('.sign-lon').textContent = lon;

        const qr = wasm.qr(`${code}\nNB ${lat} - OL ${lon}`.replaceAll(/([°']) /g, '$1'));
        const qrContainer = sign.querySelector('.sign-qr');
        qrContainer.setAttribute('viewBox', `0 0 ${qr.size} ${qr.size}`);
        qrContainer.querySelector('path').setAttribute('d', qr.path);
        qr.free(); // Lives in wasm memory
        return sign;
    }

    function closeDetail() {
        detail?.map?.remove();
        detail?.tr.remove();
        detail?.button.setAttribute('aria-expanded', 'false');
        detail = null;
    }

    /** Open the details below a table row, or close it if it is already open */
    async function toggleDetail(row, tr, button) {
        const wasOpen = detail?.button === button;
        closeDetail();
        if (wasOpen) {
            return;
        }

        const current = { button, tr: document.createElement('tr'), map: null };
        detail = current;
        button.setAttribute('aria-expanded', 'true');

        // Keep the map in view when the table itself scrolls sideways
        const content = document.createElement('div');
        content.style.cssText = `position: sticky; left: 13px; width: ${tableContainer.clientWidth - 28}px`;
        const container = document.createElement('div');
        container.style.cssText = 'flex: 1 1 280px; height: 320px; z-index: 0';
        const figures = document.createElement('div'); // The map moves below the sign on small screens
        figures.style.cssText = 'display: flex; flex-wrap: wrap; justify-content: center; gap: 13px';
        figures.append(drawSign(row), container);
        const legend = document.createElement('div');
        for (const [label, color, lat] of [['official', OFFICIAL_COLOR, row.official_lat], ['OpenStreetMap', OSM_COLOR, row.osm_lat]]) {
            if (lat !== null) {
                const dot = document.createElement('span');
                dot.style.color = color;
                dot.textContent = '\u25cf';
                legend.append(dot, ` ${label} `);
            }
        }
        content.append(figures, legend);

        const td = current.tr.insertCell();
        td.colSpan = tr.cells.length;
        td.append(content);
        tr.after(current.tr);

        try {
            const L = await loadLeaflet();
            if (detail === current) { // Not closed while loading
                current.map = drawMap(L, container, row);
            }
        } catch (error) {
            console.error(error);
            leaflet = undefined; // Allow another try
            container.textContent = `Could not show the map: ${error.message}`;
        }
    }

    function detailsButton(row, tr) {
        const button = document.createElement('button');
        button.type = 'button';
        button.textContent = 'Details';
        button.setAttribute('aria-label', `Details of ${row.official_ref || row.osm_ref || 'point without code'}`);
        button.setAttribute('aria-expanded', 'false');
        button.onclick = () => toggleDetail(row, tr, button);
        return button;
    }

    function showTable(rows) {
        const table = document.createElement('table');

        const header = table.createTHead().insertRow();
        for (const title of ['Code', 'Description', 'Issues', 'Distance', 'Details']) {
            const th = document.createElement('th');
            th.scope = 'col';
            th.textContent = title;
            header.appendChild(th);
        }

        const body = table.createTBody();
        for (const row of rows) {
            const tr = body.insertRow();
            const cells = [
                nameOf(row),
                row.description ?? '',
                row.issues.map((issue) => issue.replaceAll('_', ' ')).join(', ') || 'ok',
                row.distance_m === null ? '' : `${Math.round(row.distance_m)} m`,
                detailsButton(row, tr),
            ];
            // `append` inserts strings as text, so OSM tags cannot inject HTML
            cells.forEach((cell) => tr.insertCell().append(cell));
        }

        tableContainer.replaceChildren(table);
    }

    try {
        wasm = await import('/emergency_access_points.js');
        await wasm.default();
        const rows = JSON.parse(wasm.compare(await fetchOsm(wasm.query())));
        showTable(rows);
        const ok = rows.filter((row) => row.issues.length === 0).length;
        statusContainer.textContent = `${rows.length} points, ${ok} without issues.`;
    } catch (error) {
        console.error(error);
        statusContainer.textContent = `Could not compare the points: ${error.message}`;
    }
</script>
