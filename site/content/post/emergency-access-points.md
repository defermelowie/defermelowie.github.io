+++
title = "Emergency access points in Limburg"
date = "2026-12-31"
[taxonomies]
tags = ["openstreetmap", "gis"]
+++

Emergency access points are places with a unique code that tells emergency services where to find you, for example in a forest.
This page compares the [official list](https://crisis-limburg.be/reddingspunten/) for Belgian Limburg with the current data in [OpenStreetMap](https://www.openstreetmap.org).
A code links to the matching element in OpenStreetMap, if there is one.
The map of a point shows both positions, with a circle of 50 m around the official one.
Points that are more than 50 m apart are marked as `too far`.

> **This comparison is meant to identify survey targets**: points that are worth visiting to check the sign and its position.
> Do not copy codes or coordinates from the official list into OpenStreetMap, since its [terms of use](https://crisis-limburg.be/disclaimer/) only allow personal use.

<p id="poi-status" role="status">Loading data from OpenStreetMap&hellip;</p>

<div id="poi-table" style="overflow-x: auto"></div>

OpenStreetMap data is © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), available under the ODbL.

<!-- End of content -->

<style>
    /* The theme rounds all images, which leaves gaps between map tiles */
    #poi-table .leaflet-tile { border-radius: 0; }
</style>

<script type="module">
    const OVERPASS_URL = 'https://overpass-api.de/api/interpreter';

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
    let detail = null; // The map that is currently open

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

    function closeDetail() {
        detail?.map?.remove();
        detail?.tr.remove();
        detail?.button.setAttribute('aria-expanded', 'false');
        detail = null;
    }

    /** Open the map below a table row, or close it if it is already open */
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
        container.style.cssText = 'height: 320px; z-index: 0';
        const legend = document.createElement('div');
        for (const [label, color, lat] of [['official', OFFICIAL_COLOR, row.official_lat], ['OpenStreetMap', OSM_COLOR, row.osm_lat]]) {
            if (lat !== null) {
                const dot = document.createElement('span');
                dot.style.color = color;
                dot.textContent = '\u25cf';
                legend.append(dot, ` ${label} `);
            }
        }
        content.append(container, legend);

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

    function mapButton(row, tr) {
        const button = document.createElement('button');
        button.type = 'button';
        button.textContent = 'Map';
        button.setAttribute('aria-label', `Map of ${row.official_ref || row.osm_ref || 'point without code'}`);
        button.setAttribute('aria-expanded', 'false');
        button.onclick = () => toggleDetail(row, tr, button);
        return button;
    }

    function showTable(rows) {
        const table = document.createElement('table');

        const header = table.createTHead().insertRow();
        for (const title of ['Code', 'Description', 'Issues', 'Distance', 'Map']) {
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
                mapButton(row, tr),
            ];
            // `append` inserts strings as text, so OSM tags cannot inject HTML
            cells.forEach((cell) => tr.insertCell().append(cell));
        }

        tableContainer.replaceChildren(table);
    }

    try {
        const { default: init, query, compare } = await import('/emergency_access_points.js');
        await init();
        const rows = JSON.parse(compare(await fetchOsm(query())));
        showTable(rows);
        const ok = rows.filter((row) => row.issues.length === 0).length;
        statusContainer.textContent = `${rows.length} points, ${ok} without issues.`;
    } catch (error) {
        console.error(error);
        statusContainer.textContent = `Could not compare the points: ${error.message}`;
    }
</script>
