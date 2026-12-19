// DRAFT Railway IaC for Survival of the Damned. Not applied. See ./README.md.
// To use: copy to `.railway/railway.ts`, `npm install railway`, set the repo below,
// run `railway config plan`, review, then `railway config apply`.
import { defineRailway, github, project, service } from "railway/iac";

const REPO = "OWNER/survival-of-the-damned"; // TODO: set the GitHub repo
const BRANCH = "main";

export default defineRailway(() => {
  // Authoritative game server: private networking only, single replica (one match per process).
  const server = service("sotd-server", {
    source: github(REPO, { branch: BRANCH }),
    env: {
      RAILWAY_DOCKERFILE_PATH: "Dockerfile.server",
      PORT: "5001",
      SOTD_MIN_PLAYERS: "2",
      RUST_LOG: "info",
    },
    replicas: 1,
  });

  // Static wasm client + same-origin /ws reverse proxy to the game server.
  const web = service("sotd-web", {
    source: github(REPO, { branch: BRANCH }),
    env: {
      RAILWAY_DOCKERFILE_PATH: "Dockerfile.web",
      // Equivalent dashboard value: http://${{sotd-server.RAILWAY_PRIVATE_DOMAIN}}:${{sotd-server.PORT}}
      GAME_SERVER_URL: "http://sotd-server.railway.internal:5001",
    },
  });

  return project("survival-of-the-damned", { resources: [server, web] });
});
