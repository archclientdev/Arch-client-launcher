# source tools/mock-env.sh  — points the launcher at mockserver.py
P=${1:-18765}; B=http://127.0.0.1:$P
export ARCH_MANIFEST_URL=$B/mc/game/version_manifest_v2.json ARCH_RESOURCES_URL=$B/resources ARCH_LIBRARIES_URL=$B/libs \
  ARCH_ADOPTIUM_URL=$B/adopt ARCH_FABRIC_URL=$B/fabric ARCH_MS_URL=$B/ms ARCH_XBL_URL=$B/xbl ARCH_XSTS_URL=$B/xsts ARCH_MCSERVICES_URL=$B/mcs ARCH_MODRINTH_URL=$B/modrinth
