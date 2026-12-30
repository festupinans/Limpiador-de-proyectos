const PATHS = {
  unity: "M8 1.5 14 5v6l-6 3.5L2 11V5zM2 5l6 3.5L14 5M8 8.5v6",
  unreal: "M1.5 13 6 4.5l3 5.5 1.7-2.8L14.5 13zM11.5 3.5h.01",
  web: "M5 4 1.5 8 5 12M11 4l3.5 4-3.5 4M9.2 2.5 6.8 13.5",
  plus: "M8 3v10M3 8h10",
  search: "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.6 10.6 14 14",
  settings: "M2 4.5h6M12 4.5h2M2 11.5h2M8 11.5h6M10 2.5v4M6 9.5v4",
  up: "M8 13.5v-11M3.5 7 8 2.5 12.5 7",
  down: "M8 2.5v11M3.5 9 8 13.5 12.5 9",
  refresh: "M13.5 8a5.5 5.5 0 1 1-1.6-3.9M13.5 1.8v3h-3",
  branch: "M4.5 5v6M4.5 5a1.7 1.7 0 1 0 0-3.4A1.7 1.7 0 0 0 4.5 5zM4.5 14.4a1.7 1.7 0 1 0 0-3.4 1.7 1.7 0 0 0 0 3.4zM11.5 6a1.7 1.7 0 1 0 0-3.4 1.7 1.7 0 0 0 0 3.4zM11.5 6c0 3-7 2-7 5",
};

/** Dibujo decorativo: el texto que lo acompaña dice lo mismo. */
export function Icon({ name }: { name: keyof typeof PATHS }) {
  return (
    <svg className="icon" viewBox="0 0 16 16" aria-hidden="true">
      <path d={PATHS[name]} />
    </svg>
  );
}
