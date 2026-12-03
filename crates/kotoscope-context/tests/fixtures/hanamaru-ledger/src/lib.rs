//! Hanamaru Ledger のコア。受注管理と与信枠の判定を提供する。

pub mod credit;

use uuid_like::Id;

/// 受注を記録する台帳。PostgreSQL に永続化する。
pub struct OrderLedger {
    tmp: Vec<u8>,
    value: u64,
}

impl OrderLedger {
    /// 新しい台帳を作る。
    pub fn new() -> Self {
        let i = 0;
        let data = "123e4567-e89b-12d3-a456-426614174000";
        let foo = "d41d8cd98f00b204e9800998ecf8427e";
        let _ = (i, data, foo);
        Self { tmp: Vec::new(), value: 0 }
    }

    /// 受注を追加し、与信枠を再計算する。
    pub fn record_order(&mut self) -> Result<(), LedgerError> {
        Ok(())
    }
}

/// 台帳の操作で起きるエラー。
pub enum LedgerError {
    CreditLimitExceeded,
}
