
import { useEffect, useState } from "react";
import "./App.css";
import { open } from "@tauri-apps/plugin-dialog";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import wallLabLogo from "./assets/WallLabLogo.png";


type IconName = "grid" | "heart" | "layers" | "clock" | "sparkles" | "settings" | "search" | "sliders" | "plus" | "arrow-up-right" | "chevron-down";

function Icon({ name, size = 18 }: { name: IconName; size?: number }) {
  const paths: Record<IconName, string> = {
    grid: "M3 3h7v7H3z M14 3h7v7h-7z M14 14h7v7h-7z M3 14h7v7H3z",
    heart: "M20.8 4.6a5.5 5.5 0 0 0-7.8 0L12 5.7l-1.1-1.1a5.5 5.5 0 0 0-7.8 7.8l1.1 1.1L12 21l7.8-7.5 1.1-1.1a5.5 5.5 0 0 0-.1-7.8Z",
    layers: "m12 2 9 5-9 5-9-5 9-5Z M3 12l9 5 9-5 M3 17l9 5 9-5",
    clock: "M12 8v4l3 2 M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Z",
    sparkles: "m12 3 1.9 5.8L20 11l-6.1 2.2L12 19l-1.9-5.8L4 11l6.1-2.2L12 3Z M19 14l1.2 2.8L23 18l-2.8 1.2L19 22l-1.2-2.8L15 18l2.8-1.2L19 14Z",
    settings: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z M19.4 15a1.7 1.7 0 0 0 .3 1.9l.1.1-1.8 3.1-.2-.1a1.7 1.7 0 0 0-1.8.1l-.2.1h-3.6l-.1-.2a1.7 1.7 0 0 0-1.5-1 1.7 1.7 0 0 0-.9.3l-.2.1-3.1-1.8.1-.2a1.7 1.7 0 0 0-.1-1.8l-.1-.2v-3.6l.2-.1a1.7 1.7 0 0 0 1-1.5 1.7 1.7 0 0 0-.3-.9l-.1-.2 1.8-3.1.2.1a1.7 1.7 0 0 0 1.8-.1l.2-.1h3.6l.1.2a1.7 1.7 0 0 0 1.5 1 1.7 1.7 0 0 0 .9-.3l.2-.1 3.1 1.8-.1.2a1.7 1.7 0 0 0 .1 1.8l.1.2v3.6l-.2.1a1.7 1.7 0 0 0-1 1.5Z",
    search: "m20 20-4.4-4.4 M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0Z",
    sliders: "M4 21v-7 M4 10V3 M12 21v-9 M12 8V3 M20 21v-5 M20 12V3 M2 14h4 M10 8h4 M18 16h4",
    plus: "M12 5v14 M5 12h14",
    "arrow-up-right": "M7 17 17 7 M7 7h10v10",
    "chevron-down": "m6 9 6 6 6-6"
  };
  return <svg className="ui-icon" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={paths[name]} /></svg>;
}

type Wallpaper = {
  name: string;
  category: string;
  style: string;
  path?: string;
  favorite: boolean;
};

const navigation = [
  { icon: "grid", label: "Library" },
  { icon: "heart", label: "Favorites" },
  { icon: "layers", label: "Collections" },
  { icon: "clock", label: "Recently added" },
];

function MainApp() {
  const [active, setActive] = useState("Library");
  const [search, setSearch] = useState("");
  const [wallpapers, setWallpapers] = useState<Wallpaper[]>([]);
  const [applyingPath, setApplyingPath] = useState<string | null>(null);
  const [activeAnimatedPath, setActiveAnimatedPath] = useState<string | null>(null);
  const [libraryLoaded, setLibraryLoaded] = useState(false);
  const [permissionsReady, setPermissionsReady] = useState(false);

  useEffect(() => {
    let cancelled = false;

    const load = async () => {
      try {
        const saved = await invoke<Wallpaper[]>("load_wallpapers");
        const restored = Array.isArray(saved) ? saved : [];

        for (const wallpaper of restored) {
          if (!wallpaper.path) continue;

          try {
            await invoke("allow_wallpaper", { path: wallpaper.path });
          } catch (error) {
            console.error(
              `Could not restore permission for ${wallpaper.name}:`,
              error
            );
          }
        }

        let restoredActivePath: string | null = null;
        try {
          restoredActivePath = await invoke<string | null>("load_active_wallpaper");
          if (restoredActivePath) {
            await invoke("allow_wallpaper", { path: restoredActivePath });
            if (/\.(mp4|webm)$/i.test(restoredActivePath)) {
              await invoke("start_animated_wallpaper", { path: restoredActivePath });
            } else {
              await invoke("set_wallpaper", { path: restoredActivePath });
            }
          }
        } catch (error) {
          console.error("Could not restore the last applied wallpaper:", error);
        }

        if (!cancelled) {
          setWallpapers(restored);
          setActiveAnimatedPath(
            restoredActivePath && /\.(mp4|webm)$/i.test(restoredActivePath)
              ? restoredActivePath
              : null
          );
          setPermissionsReady(true);
          setLibraryLoaded(true);
        }
      } catch (error) {
        console.error("Could not load WallLab library:", error);

        if (!cancelled) {
          setWallpapers([]);
          setPermissionsReady(true);
          setLibraryLoaded(true);
        }
      }
    };

    load();

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!libraryLoaded) return;

    invoke("save_wallpapers", { wallpapers }).catch((error) => {
      console.error("Could not save WallLab library:", error);
    });
  }, [wallpapers, libraryLoaded]);

  const importWallpapers = async () => {
    try {
      const files = await open({
        multiple: true,
        directory: false,
        filters: [
          {
            name: "Images",
            extensions: ["png", "jpg", "jpeg", "webp"],
          },
          {
            name: "Videos",
            extensions: ["mp4", "webm"],
          },
        ],
      });

      if (!files) return;

      const selectedFiles = Array.isArray(files) ? files : [files];
      const imported: Wallpaper[] = [];

      for (const file of selectedFiles) {
        try {
          await invoke("allow_wallpaper", { path: file });

          const fileName = file.split(/[\\/]/).pop() || "Wallpaper";

          imported.push({
            name: fileName.replace(/\.[^.]+$/, ""),
            category: "Imported",
            style: "soft",
            path: file,
            favorite: false,
          });
        } catch (error) {
          console.error("Could not import file:", file, error);
        }
      }

      if (imported.length > 0) {
        setWallpapers((previous) => [...imported, ...previous]);
        setActive("Library");
      } else {
        window.alert("Could not import the selected files.");
      }
    } catch (error) {
      console.error("Import failed:", error);
      window.alert(`Import failed: ${String(error)}`);
    }
  };

  const applyWallpaper = async (wallpaper: Wallpaper) => {
    if (!wallpaper.path) return;

    setApplyingPath(wallpaper.path);

    try {
      await invoke("allow_wallpaper", { path: wallpaper.path });
      if (/\.(mp4|webm)$/i.test(wallpaper.path)) {
        await invoke("start_animated_wallpaper", { path: wallpaper.path });
        await invoke("save_active_wallpaper", { path: wallpaper.path });
        setActiveAnimatedPath(wallpaper.path);
      } else {
        await invoke("stop_animated_wallpaper");
        await invoke("set_wallpaper", { path: wallpaper.path });
        await invoke("save_active_wallpaper", { path: wallpaper.path });
        setActiveAnimatedPath(null);
      }
      window.alert(`${wallpaper.name} applied successfully!`);
    } catch (error) {
      console.error("Could not apply wallpaper:", error);
      window.alert(`Could not apply wallpaper: ${String(error)}`);
    } finally {
      setApplyingPath(null);
    }
  };

  const toggleFavorite = (wallpaper: Wallpaper) => {
    setWallpapers((previous) =>
      previous.map((item) =>
        item === wallpaper
          ? { ...item, favorite: !item.favorite }
          : item
      )
    );
  };

  const filtered = wallpapers.filter((wallpaper) =>
    wallpaper.name.toLowerCase().includes(search.toLowerCase())
  );

  const displayedWallpapers = filtered.filter((wallpaper) => {
    if (active === "Favorites") return wallpaper.favorite;
    if (active === "Recently added") return wallpaper.category === "Imported";
    if (active === "Animated") {
      return /\.(mp4|webm)$/i.test(wallpaper.path || "");
    }
    return true;
  });

  const isVideo = (path: string) => /\.(mp4|webm)$/i.test(path);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <img className="brand-logo" src={wallLabLogo} alt="WallLab" />
        </div>

        <div className="side-section">
          <span className="side-label">YOUR SPACE</span>

          {navigation.map((item) => (
            <button
              key={item.label}
              className={`side-link ${active === item.label ? "selected" : ""}`}
              onClick={() => setActive(item.label)}
            >
              <span className="side-icon"><Icon name={item.icon as IconName} /></span>
              {item.label}
            </button>
          ))}
        </div>

        <div className="side-section">
          <span className="side-label">PERSONALIZE</span>

          <button
            className={`side-link ${active === "Animated" ? "selected" : ""}`}
            onClick={() => setActive("Animated")}
          >
            <span className="side-icon"><Icon name="sparkles" /></span>
            Animated
          </button>

          <button
            className={`side-link ${active === "Settings" ? "selected" : ""}`}
            onClick={() => setActive("Settings")}
          >
            <span className="side-icon"><Icon name="settings" /></span>
            Settings
          </button>
        </div>

        <div className="sidebar-footer">
          <div className="avatar">W</div>
          <div>
            <strong>My workspace</strong>
            <span>Personal library</span>
          </div>
          <span className="more">···</span>
        </div>
      </aside>

      <main className="main-content">
        <header className="topbar">
          <div className="breadcrumb">
            <span>WallLab</span>
            <span className="crumb-divider">/</span>
            <strong>{active}</strong>
          </div>

          <div className="top-actions">
            <span className="status-dot" />
            <span className="local-label">Local library</span>
            <button className="profile-button">G</button>
          </div>
        </header>

        <div className="page-content">
          <section className="welcome-row">
            <div>
              <div className="overline">YOUR PERSONAL SPACE</div>
              <h1>
                Make it <span>yours.</span>
              </h1>
              <p className="intro">
                A little inspiration for the space you see every day.
              </p>
            </div>

            <button className="add-button" onClick={importWallpapers}>
              <Icon name="plus" size={17} /> Add wallpapers
            </button>
          </section>

          {active === "Library" && (
            <section className="featured">
              <div className="featured-art">
                <div className="sun" />
                <div className="planet planet-one" />
                <div className="planet planet-two" />

                <div className="featured-caption">
                  <span className="featured-tag">WALLPAPER SPOTLIGHT</span>
                  <h2>
                    Find your
                    <br />
                    next atmosphere.
                  </h2>
                  <p>Your desktop, your world.</p>
                </div>

                <div className="art-orbit orbit-one" />
                <div className="art-orbit orbit-two" />
              </div>

              <div className="featured-side">
                <div className="feature-symbol">✳</div>
                <span className="side-label">A FRESH CANVAS</span>
                <h3>
                  Your space
                  <br />
                  starts here.
                </h3>
                <p>
                  Bring your favorite images together and make your desktop
                  feel like yours.
                </p>
                <div className="feature-bottom">
                  <span>01 — YOUR LIBRARY</span>
                  <span>↗</span>
                </div>
              </div>
            </section>
          )}

          <section className="library-section">
            <div className="section-heading">
              <div>
                <div className="overline">
                  {active === "Library"
                    ? "COLLECT YOUR INSPIRATION"
                    : active.toUpperCase()}
                </div>

                <h2>
                  {active === "Library" ? "Your collection" : active}{" "}
                  <span className="count">{displayedWallpapers.length}</span>
                </h2>
              </div>

              <button className="view-button" onClick={() => setActive("Library")}>
                View all <Icon name="arrow-up-right" size={13} />
              </button>
            </div>

            <div className="filter-row">
              <label className="search-box">
                <Icon name="search" size={17} />
                <input
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                  placeholder="Search your wallpapers"
                />
                <kbd>⌘ K</kbd>
              </label>

              <button className="filter-button">
                <Icon name="sliders" size={16} /> <span>Filters</span>
              </button>

              <button
                className="sort-button"
                onClick={() => setWallpapers((previous) => [...previous].reverse())}
              >
                Recently added <Icon name="chevron-down" size={13} />
              </button>
            </div>

            {active === "Settings" ? (
              <div className="no-results">
                Settings will be available in a future update.
              </div>
            ) : active === "Collections" ? (
              <div className="no-results">
                Collections are coming soon.
              </div>
            ) : (
              <div className="wallpaper-grid">
                {!libraryLoaded || !permissionsReady ? (
                  <p className="no-results">Loading your library...</p>
                ) : displayedWallpapers.length === 0 ? (
                  <div className="no-results">
                    {search
                      ? "No wallpapers found."
                      : active === "Favorites"
                        ? "You haven't added any favorites yet."
                        : active === "Animated"
                          ? "Import an MP4 or WEBM to get started."
                          : "Your library is empty. Import your first wallpaper!"}
                    <div>
                      <button className="add-button" onClick={importWallpapers}>
                        <Icon name="plus" size={17} /> Import wallpapers
                      </button>
                    </div>
                  </div>
                ) : (
                  displayedWallpapers.map((wallpaper, index) => (
                    <article
                      className="wallpaper-card"
                      key={`${wallpaper.path || wallpaper.name}-${index}`}
                    >
                      <div className={`wallpaper-art ${wallpaper.style}`}>
                        {wallpaper.path ? (
                          isVideo(wallpaper.path) ? (
                            <video
                              className="wallpaper-video"
                              src={convertFileSrc(wallpaper.path)}
                              autoPlay
                              muted
                              loop
                              playsInline
                            />
                          ) : (
                            <img
                              className="wallpaper-image"
                              src={convertFileSrc(wallpaper.path)}
                              alt={wallpaper.name}
                            />
                          )
                        ) : null}

                        <button
                          className="favorite-button"
                          aria-label="Favorite"
                          onClick={() => toggleFavorite(wallpaper)}
                        >
                          {wallpaper.favorite ? "♥" : "♡"}
                        </button>

                        <span className="image-number">
                          {String(index + 1).padStart(2, "0")}
                        </span>
                      </div>

                      <div className="wallpaper-info">
                        <div>
                          <strong>{wallpaper.name}</strong>
                          <span>{wallpaper.category}</span>
                        </div>

                        {wallpaper.path ? (
                          <div className="wallpaper-card-actions">
                            <button
                              className="apply-button"
                              onClick={() => applyWallpaper(wallpaper)}
                              disabled={applyingPath !== null}
                            >
                              {applyingPath === wallpaper.path ? "Applying..." : activeAnimatedPath === wallpaper.path ? "Playing" : "Apply"}
                            </button>
                            {activeAnimatedPath === wallpaper.path && (
                              <button className="card-menu" onClick={async () => {
                                try {
                                  await invoke("stop_animated_wallpaper");
                                  await invoke("save_active_wallpaper", { path: null });
                                  setActiveAnimatedPath(null);
                                } catch (error) { window.alert(String(error)); }
                              }}>Stop</button>
                            )}
                          </div>
                        ) : (
                          <span className="card-menu">Preview</span>
                        )}
                      </div>
                    </article>
                  ))
                )}
              </div>
            )}
          </section>
        </div>
      </main>
    </div>
  );
}

function WallpaperPlayer() {
  const path = new URLSearchParams(window.location.search).get("path");
  if (!path) return <div style={{ width: "100vw", height: "100vh", background: "#000" }} />;
  return <video autoPlay muted loop playsInline preload="auto" src={convertFileSrc(path)} style={{ position: "fixed", inset: 0, width: "100vw", height: "100vh", objectFit: "cover", background: "#000", pointerEvents: "none" }} />;
}

function App() {
  const isPlayer = new URLSearchParams(window.location.search).get("player") === "1";
  return isPlayer ? <WallpaperPlayer /> : <MainApp />;
}

export default App;
