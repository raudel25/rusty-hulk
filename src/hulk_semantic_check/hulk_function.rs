use super::HulkType;

pub struct HulkFunction<'a> {
    pub name: &'a String,
    pub parameters: Vec<Option<&'a HulkType<'a>>>,
    pub return_type: Option<&'a HulkType<'a>>,
}

impl PartialEq for HulkFunction<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl Eq for HulkFunction<'_> {}

impl<'a> HulkFunction<'a> {
    pub fn new(
        name: &'a String,
        parameters: Vec<Option<&'a HulkType>>,
        return_type: Option<&'a HulkType>,
    ) -> Self {
        Self {
            name,
            parameters,
            return_type,
        }
    }

    pub fn can_evaluate(&self, exprs: Vec<HulkType>) -> bool {
        if self.parameters.len() != exprs.len() {
            return false;
        }
        for (i, param) in self.parameters.iter().enumerate() {
            if let Some(param_type) = param {
                if !param_type.is_subtype_of(&exprs[i]) {
                    return false;
                }
            } else {
                // If the parameter is None, we assume it can accept any type
                continue;
            }
        }
        true
    }
}
