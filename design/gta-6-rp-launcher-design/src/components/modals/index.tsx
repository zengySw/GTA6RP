import { useLauncher } from "../../state";
import { ArticleModal } from "./ArticleModal";
import { CacheModal, CancelDownloadModal, CloseModal, LogoutModal, StopGameModal, TwoFaOffModal, UninstallModal, WhitelistModal } from "./ConfirmModals";
import { ErrorModal, RepairModal } from "./ErrorModals";
import { InstallModal, MoveModal } from "./InstallModals";
import { SupportModal } from "./SupportModal";

export function Modals() {
  const { modal: m } = useLauncher();
  if (!m) return null;
  switch (m.type) {
    case "article":
      return <ArticleModal id={m.id} />;
    case "whitelist":
      return <WhitelistModal id={m.id} />;
    case "support":
      return <SupportModal attach={m.attach} />;
    case "install":
      return <InstallModal />;
    case "move":
      return <MoveModal />;
    case "error":
      return <ErrorModal />;
    case "repair":
      return <RepairModal />;
    case "close":
      return <CloseModal />;
    case "cache":
      return <CacheModal />;
    case "logout":
      return <LogoutModal />;
    case "stopGame":
      return <StopGameModal />;
    case "cancelDownload":
      return <CancelDownloadModal />;
    case "uninstall":
      return <UninstallModal />;
    case "twofaOff":
      return <TwoFaOffModal />;
    default:
      return null;
  }
}
