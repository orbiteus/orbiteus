import type { ReactNode } from "react";
import { Navigate, Route, Routes } from "react-router";

import { AppShell } from "@/components/layout/AppShell";
import { AccessPage } from "@/features/admin/AccessPage";
import { AgentRunsPage } from "@/features/admin/AgentRunsPage";
import { AgentsPage } from "@/features/admin/AgentsPage";
import { AiCredentialsPage } from "@/features/admin/AiCredentialsPage";
import { AttachmentsPage } from "@/features/admin/AttachmentsPage";
import { AuditPage } from "@/features/admin/AuditPage";
import { CompaniesPage } from "@/features/admin/CompaniesPage";
import { ConnectorsPage } from "@/features/admin/ConnectorsPage";
import { MailPage } from "@/features/admin/MailPage";
import { ModelsPage } from "@/features/admin/ModelsPage";
import { ModulesPage } from "@/features/admin/ModulesPage";
import { ParametersPage } from "@/features/admin/ParametersPage";
import { PartnersPage } from "@/features/admin/PartnersPage";
import { RolesPage } from "@/features/admin/RolesPage";
import { RulesPage } from "@/features/admin/RulesPage";
import { SequencesPage } from "@/features/admin/SequencesPage";
import { SystemPage } from "@/features/admin/SystemPage";
import { TokensPage } from "@/features/admin/TokensPage";
import { UsersPage } from "@/features/admin/UsersPage";
import { WebhooksPage } from "@/features/admin/WebhooksPage";
import { AssistantPage } from "@/features/assistant/AssistantPage";
import { ConsentPage } from "@/features/auth/ConsentPage";
import { ForgotPasswordPage } from "@/features/auth/ForgotPasswordPage";
import { LoginPage } from "@/features/auth/LoginPage";
import { ResetPasswordPage } from "@/features/auth/ResetPasswordPage";
import { DashboardPage } from "@/features/dashboard/DashboardPage";
import { InboundPage } from "@/features/inbound/routes/InboundPage";
import { KnowledgePage } from "@/features/knowledge/KnowledgePage";
import { PortalPage, ShareLandingPage } from "@/features/portal/PortalPage";
import { LanguagesPage } from "@/features/settings/LanguagesPage";
import { SecurityPage } from "@/features/settings/SecurityPage";
import { WelcomePage } from "@/features/welcome/WelcomePage";
import { isAdmin, useMe } from "@/lib/auth";

function AdminOnly({ children }: { children: ReactNode }) {
  const me = useMe();
  if (me.isLoading) return null;
  if (!isAdmin(me.data)) return <Navigate to="/" replace />;
  return children;
}

export function App() {
  return (
    <Routes>
      <Route path="/login" element={<LoginPage />} />
      <Route path="/forgot-password" element={<ForgotPasswordPage />} />
      <Route path="/reset/:token" element={<ResetPasswordPage />} />
      <Route path="/s/:token" element={<ShareLandingPage />} />
      <Route path="/portal" element={<PortalPage />} />
      <Route path="/welcome" element={<WelcomePage />} />
      <Route path="/oauth/consent" element={<ConsentPage />} />
      <Route element={<AppShell />}>
        <Route path="/" element={<DashboardPage />} />
        <Route path="/inbound" element={<InboundPage />} />
        <Route path="/knowledge" element={<KnowledgePage />} />
        <Route path="/settings/security" element={<SecurityPage />} />
        <Route path="/settings/languages" element={<LanguagesPage />} />
        <Route path="/assistant" element={<AssistantPage />} />
        <Route
          path="/admin/companies"
          element={
            <AdminOnly>
              <CompaniesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/partners"
          element={
            <AdminOnly>
              <PartnersPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/users"
          element={
            <AdminOnly>
              <UsersPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/modules"
          element={
            <AdminOnly>
              <ModulesPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/tokens"
          element={
            <AdminOnly>
              <TokensPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/connectors"
          element={
            <AdminOnly>
              <ConnectorsPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/audit"
          element={
            <AdminOnly>
              <AuditPage />
            </AdminOnly>
          }
        />
        <Route
          path="/admin/system"
          element={
            <AdminOnly>
              <SystemPage />
            </AdminOnly>
          }
        />
        <Route path="/admin/ai" element={<AiCredentialsPage />} />
        <Route path="/admin/agents" element={<AgentsPage />} />
        <Route path="/admin/agent-runs" element={<AgentRunsPage />} />
        <Route path="/admin/roles" element={<RolesPage />} />
        <Route path="/admin/access" element={<AccessPage />} />
        <Route path="/admin/mail" element={<MailPage />} />
        <Route path="/admin/webhooks" element={<WebhooksPage />} />
        <Route path="/admin/attachments" element={<AttachmentsPage />} />
        <Route path="/admin/objects" element={<ModelsPage />} />
        <Route path="/admin/rules" element={<RulesPage />} />
        <Route path="/admin/parameters" element={<ParametersPage />} />
        <Route path="/admin/sequences" element={<SequencesPage />} />
      </Route>
      <Route path="*" element={<Navigate to="/" replace />} />
    </Routes>
  );
}
