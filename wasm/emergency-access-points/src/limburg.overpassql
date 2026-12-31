[out:json][timeout:60];
area["ISO3166-2"="BE-VLI"]->.limburg;
(
  nwr["emergency"="access_point"](area.limburg);
  nwr["highway"="emergency_access_point"](area.limburg);
);
out center meta;

{{style:
*[emergency=access_point]
{ color: #ff9900; fill-color: #ff9900; }
*[highway=emergency_access_point]
{ color: #e41a1c; fill-color: #e41a1c; }
*[emergency=access_point][highway=emergency_access_point]
{ color: #4daf4a; fill-color: #4daf4a; }
}}
