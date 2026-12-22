use crate::usr::usr1001::api_dto::{InspectionError, ViewerAuditRow, ViewerDetail};

/// USR1001 在同一讀取快照內完成管理核權與目標檢視者定位。
pub(crate) trait ViewerInspectionDao {
    type Transaction<'a>: ViewerInspectionTransaction
    where
        Self: 'a;

    async fn authorize<'a>(
        &'a self,
        token_hash: &str,
        viewer_id: &str,
    ) -> Result<(Self::Transaction<'a>, ViewerDetail), InspectionError>;
}

pub(crate) trait ViewerInspectionTransaction {
    async fn audit_rows(&mut self, viewer_id: &str)
    -> Result<Vec<ViewerAuditRow>, InspectionError>;

    async fn report_access(
        &mut self,
        viewer_id: &str,
    ) -> Result<Vec<(&'static str, bool)>, InspectionError>;

    async fn finish(self) -> Result<(), InspectionError>;
}
